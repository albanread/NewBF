//! `newbf-runtime` — the NewBF runtime. **Manual memory, no GC.**
//!
//! This is the inverse of the rest of the portfolio's tracing-GC bet,
//! and it is Beef's signature. The runtime provides:
//!
//!   - **An explicit heap** — `new`/`delete`, `scope` (scope-bound)
//!     allocations, allocator-qualified alloc/free, and append
//!     allocations, with first-class custom allocators.
//!   - **The debug memory guard** (on by default in debug, stripped in
//!     release):
//!       * **stomp allocator** — guard-page-per-allocation, unmap on
//!         free, so use-after-free / overrun faults deterministically at
//!         the offending access (port of `E:\beef\BeefRT\rt\
//!         StompAlloc.cpp`);
//!       * **leak ledger** — per-allocation site tracking + a real-time
//!         leak report;
//!       * **double-free guard** — freed objects are marked and a second
//!         delete is caught.
//!   - **Reflection metadata** emission/lookup, and the **FFI machinery**
//!     (calling-convention dispatcher, callback bridge, buffer
//!     marshalling) lifted from NewCormanLisp.
//!
//! The only OS dependency is a virtual-memory + threads shim (the stomp
//! allocator needs guard pages). Release builds fall through to a fast
//! allocator. Beef's optional conservative GC (`corlib GC.bf`) is a later,
//! opt-in mode — never the default.
//!
//! Lands in SPRINTS.md Sprints 09–11. Reference: `E:\beef\BeefRT\rt\`.
//!
//! **Live now:** the signal-safe Win64 crash-dump handler ([`crash_dump`]) —
//! the SEH consumer for `trap`/`debugtrap` and any fault, so a
//! crash-under-development prints a dump instead of dying silently. Its
//! memory-guard section is a hook the stomp allocator fills in Sprints 09–11.

mod crash_dump;
pub mod guard;
mod process;
mod socket;
mod threads;

pub use process::*;
pub use socket::*;
pub use threads::*;

#[cfg(windows)]
pub use crash_dump::ensure_stack_overflow_reserve_this_thread;
pub use crash_dump::{
    install_crash_handler, newbf_install_crash_handler, limit_comptime, set_fault_message, note_free, note_memory_guard_installed,
    update_guard_metrics,
};

pub use guard::sites::{format_site, register_alloc_sites, AllocSiteRaw};
pub use guard::{GuardMode, LeakReport, live_count, report_leaks, reset, set_guard_mode};

// ──────────────────────────────────────────────────────────────────── //
// Alloc-path C-ABI: route through the guard mode                       //
// ──────────────────────────────────────────────────────────────────── //
//
// The two stable C-ABI symbols the alloc path routes through (`new`/`delete`
// → `newbf_alloc`/`newbf_free`, memory-safety.md §4/§5). JIT'd and AOT'd Beef
// code calls these by name; the JIT resolves them as **ORC absolute symbols**
// (the host-EXE Rust addresses), registered in `OrcJit::from_ir` — see
// `newbf-llvm/src/jit.rs` and memory-safety.md §A0.
//
// MS-T1: the bodies now route through `guard::route_*`, selected by a runtime
// mode flag (memory-safety.md §A5). The **DEFAULT mode is Thunk** (straight
// malloc/free passthrough), so un-guarded callers — MS-T0's smoke test and the
// run-corpus, which don't enable the guard until MS-T3 — keep working
// unchanged. The Stomp guard activates only on `newbf_set_guard_mode(Stomp)`.
// The C-ABI signatures are byte-identical to MS-T0 (the ABI is the contract
// MS-T2's call sites depend on).

/// Allocate `size` bytes. `type_id` / `site_id` are guard metadata
/// (`StructId.0` for objects, `-1` for arrays/raw, `-2` for an array of
/// 16-aligned elements; the alloc-site index),
/// consumed by the stomp allocator in `Stomp` mode and ignored in `Thunk`
/// mode. Returns a front-aligned base pointer, or null on failure / negative
/// size.
///
/// # Safety
/// C-ABI export; the returned pointer must eventually be passed to
/// [`newbf_free`] **in the same guard mode**. Callers must not read/write past
/// `size` bytes (in `Stomp` mode an overrun past the page faults).
#[unsafe(no_mangle)]
pub extern "C" fn newbf_alloc(size: i64, type_id: i32, site_id: i32) -> *mut u8 {
    if size < 0 {
        return core::ptr::null_mut();
    }
    if type_id == ALIGNED_ARRAY {
        let p = guard::route_alloc(size as usize + 8, -1, site_id as u32);
        return if p.is_null() { p } else { p.wrapping_add(8) };
    }
    guard::route_alloc(size as usize, type_id, site_id as u32)
}

/// The `type_id` of an array whose elements must lie at a multiple of 16: the
/// 8-byte count stands before them, so the block begins at a multiple of 16
/// plus 8. Every block of the allocators begins at a multiple of 16, so
/// [`newbf_free`] knows such a one by its address.
const ALIGNED_ARRAY: i32 = -2;

/// Free a pointer previously returned by [`newbf_alloc`]. A null pointer is a
/// no-op (matching `free(NULL)`). In `Stomp` mode the ledger maps the user
/// pointer to its allocation base and a double/wild free aborts with a crash
/// dump; in `Thunk` mode it forwards to `free`.
///
/// # Safety
/// C-ABI export; `ptr` must be null or a pointer returned by [`newbf_alloc`]
/// in the current guard mode and (in `Thunk` mode) not already freed.
#[unsafe(no_mangle)]
pub extern "C" fn newbf_free(ptr: *mut u8) {
    let ptr = if ptr as usize % 16 == 8 { ptr.wrapping_sub(8) } else { ptr };
    guard::route_free(ptr);
}

// ──────────────────────────────────────────────────────────────────── //
// Guard lifecycle C-ABI (memory-safety.md §A5/§A6, §4)                 //
// ──────────────────────────────────────────────────────────────────── //

/// Mode values for the C-ABI [`newbf_set_guard_mode`]: 0 = Thunk
/// (passthrough), 1 = Stomp (debug guard). Any other value selects Thunk.
///
/// # Safety
/// C-ABI export; no pointers, always safe to call.
#[unsafe(no_mangle)]
pub extern "C" fn newbf_set_guard_mode(mode: i32) {
    let m = if mode == 1 {
        GuardMode::Stomp
    } else {
        GuardMode::Thunk
    };
    set_guard_mode(m);
}

/// Clear the guard ledger and release all quarantined VM ranges (the in-process
/// corpus harness calls this between programs — memory-safety.md §4). No-op if
/// the guard was never used.
///
/// # Safety
/// C-ABI export; no pointers, always safe to call. Must not be called
/// concurrently with live guarded allocations of pointers still in use.
#[unsafe(no_mangle)]
pub extern "C" fn newbf_guard_reset() {
    guard::reset();
}

/// Print the current leak report (still-live, non-comptime allocations) to
/// stderr and return the count. The atexit/explicit leak report
/// (memory-safety.md §A4).
///
/// # Safety
/// C-ABI export; no pointers, always safe to call.
#[unsafe(no_mangle)]
pub extern "C" fn newbf_guard_report_leaks() -> u64 {
    use std::io::Write as _;
    let leaks = report_leaks();
    let mut stderr = std::io::stderr();
    if leaks.is_empty() {
        let _ = writeln!(stderr, "newbf guard: no leaks");
    } else {
        let _ = writeln!(stderr, "newbf guard: {} leak(s)", leaks.len());
        for l in &leaks {
            // MS-T7: name the leaking allocation's site when it resolves against
            // the registered table; otherwise show the bare site_id + address.
            match format_site(l.site_id) {
                Some(name) => {
                    let _ = writeln!(
                        stderr,
                        "  leak: {name} (ptr={:#018x} size={} type_id={})",
                        l.ptr, l.size, l.type_id
                    );
                }
                None => {
                    let _ = writeln!(
                        stderr,
                        "  leak: ptr={:#018x} size={} type_id={} site_id={}",
                        l.ptr, l.size, l.type_id, l.site_id
                    );
                }
            }
        }
    }
    let _ = stderr.flush();
    leaks.len() as u64
}

/// Register the module's `__newbf_alloc_sites` table (base pointer + entry
/// count) so a UAF / double-free / leak report names `<function> @ file:line`
/// (memory-safety.md §A7, MS-T7). The C-ABI seam: a host calls this once after
/// the module is JIT'd / loaded with the table's address (JIT hosts resolve it
/// via the same `lookup`; AOT can call this from the entry stub — MS-T3b). A
/// null `ptr` / `count == 0` clears the table.
///
/// # Safety
/// C-ABI export. `ptr` must point to `count` valid `{ char8* function, char8*
/// file, i32 line }` entries (the emitted `%struct.AllocSite` layout) that stay
/// valid for as long as any report may run. See [`register_alloc_sites`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_register_alloc_sites(ptr: *const AllocSiteRaw, count: i64) {
    let count = if count < 0 { 0 } else { count as usize };
    // SAFETY: forwarded per this export's contract.
    unsafe { register_alloc_sites(ptr, count) };
}

/// Enter a comptime evaluation scope: allocations until the matching
/// [`newbf_guard_exit_comptime`] are tagged comptime and excluded from leak
/// reports (memory-safety.md §A6). Called by `newbf-comptime` around the
/// per-call JIT in a later task.
///
/// # Safety
/// C-ABI export; no pointers, always safe to call. Must be paired with
/// [`newbf_guard_exit_comptime`].
#[unsafe(no_mangle)]
pub extern "C" fn newbf_guard_enter_comptime() {
    guard::guard_enter_comptime();
}

/// Exit a comptime evaluation scope (pair of [`newbf_guard_enter_comptime`]).
///
/// # Safety
/// C-ABI export; no pointers, always safe to call.
#[unsafe(no_mangle)]
pub extern "C" fn newbf_guard_exit_comptime() {
    guard::guard_exit_comptime();
}

// ──────────────────────────────────────────────────────────────────── //
// Console output: one portable C-ABI seam                              //
// ──────────────────────────────────────────────────────────────────── //
//
// corlib `Console.WriteBytes` calls `newbf_console_write` rather than an OS
// API, so the same Beef source runs on Windows (GetStdHandle + WriteFile,
// exactly what Console.bf used to call itself) and POSIX (write(2) on fd 1).
// Unbuffered and length-based on both, so redirected output is captured in
// order. The JIT binds it as an ORC absolute symbol; AOT links it from the
// runtime staticlib.

#[cfg(windows)]
unsafe extern "system" {
    fn GetStdHandle(n: u32) -> *mut core::ffi::c_void;
    fn WriteFile(
        h: *mut core::ffi::c_void,
        buf: *const core::ffi::c_void,
        len: u32,
        written: *mut u32,
        overlapped: *mut core::ffi::c_void,
    ) -> i32;
}

/// Write `len` bytes at `buf` to standard output, unbuffered.
///
/// # Safety
/// `buf` must point to `len` readable bytes (or `len <= 0`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_console_write(buf: *const u8, len: i32) {
    if buf.is_null() || len <= 0 {
        return;
    }
    #[cfg(windows)]
    unsafe {
        let h = GetStdHandle(-11i32 as u32);
        let mut written = 0u32;
        WriteFile(h, buf.cast(), len as u32, &mut written, core::ptr::null_mut());
    }
    #[cfg(unix)]
    unsafe {
        let mut off = 0usize;
        let total = len as usize;
        while off < total {
            let n = libc::write(1, buf.add(off) as *const libc::c_void, total - off);
            if n < 0 {
                if *libc_errno() == libc::EINTR {
                    continue;
                }
                return;
            }
            off += n as usize;
        }
    }
}

/// N41: [`newbf_console_write`] of the bytes and a line end, in one call to
/// the system: a line that one thread writes is not broken by another's.
///
/// # Safety
/// `buf` must point to `len` readable bytes (or `len <= 0`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_console_write_line(buf: *const u8, len: i32) {
    let len = if buf.is_null() { 0 } else { len.max(0) as usize };
    const END: &[u8; 1] = b"\n";
    #[cfg(unix)]
    unsafe {
        let parts = [
            libc::iovec { iov_base: if len == 0 { END.as_ptr() } else { buf } as *mut _, iov_len: len },
            libc::iovec { iov_base: END.as_ptr() as *mut _, iov_len: 1 },
        ];
        let n = loop {
            let n = libc::writev(1, parts.as_ptr(), 2);
            if n >= 0 || *libc_errno() != libc::EINTR {
                break n;
            }
        };
        // A pipe with little room takes a part: the rest as before.
        if n >= 0 && (n as usize) < len {
            newbf_console_write(buf.add(n as usize), (len - n as usize) as i32);
        }
        if n >= 0 && (n as usize) <= len {
            newbf_console_write(END.as_ptr(), 1);
        }
    }
    #[cfg(not(unix))]
    {
        let mut line = Vec::with_capacity(len + 1);
        line.extend_from_slice(unsafe { core::slice::from_raw_parts(if len == 0 { END.as_ptr() } else { buf }, len) });
        line.push(b'\n');
        unsafe { newbf_console_write(line.as_ptr(), line.len() as i32) };
    }
}

#[cfg(unix)]
unsafe fn libc_errno() -> *mut i32 {
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    unsafe {
        libc::__error()
    }
    #[cfg(not(any(target_os = "macos", target_os = "ios")))]
    unsafe {
        libc::__errno_location()
    }
}

// ──────────────────────────────────────────────────────────────────── //
// N7: number text and console input                                    //
// ──────────────────────────────────────────────────────────────────── //
//
// Pure Rust (no OS call): the corlib's float ToString / Parse go through
// these so the shortest round-trip rendering and correct rounding come from
// one place. Integer formatting is plain Beef in the corlib.

/// N34: the `"R"` format: the shortest digits that round-trip, positional
/// while the exponent is in `-4..max_exp`, else `d.ddde+XX` (two digits of
/// exponent at least), as C's `%g` lays a number out.
fn round_trip_text(sci: String, plain: String, max_exp: i32) -> String {
    let Some((digits, exp)) = sci.split_once('e') else { return plain };
    let exp: i32 = exp.parse().unwrap_or(0);
    if (-4..max_exp).contains(&exp) {
        return plain;
    }
    format!("{digits}e{}{:02}", if exp < 0 { '-' } else { '+' }, exp.abs())
}

/// Render `v` into `buf` (capacity `cap`): `prec < 0` is the shortest text
/// that round-trips (`1`, `0.1`, `1e+300` as `1e300`; `-2`: as an f32), `prec >= 0` is fixed
/// with `prec` decimals; `-3` and `-4` (an f32) are the `"R"` format. Returns the byte length written (truncated to `cap`).
///
/// # Safety
/// `buf` must point to `cap` writable bytes (or `cap <= 0`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_f64_format(v: f64, prec: i32, buf: *mut u8, cap: i32) -> i32 {
    if buf.is_null() || cap <= 0 {
        return 0;
    }
    let s = if v.is_nan() {
        "NaN".to_string()
    } else if v.is_infinite() {
        if v > 0.0 { "Infinity".to_string() } else { "-Infinity".to_string() }
    } else if prec >= 0 {
        // N37: as upstream, of the 15 (a float32: 7) digits the type holds.
        let how = prec / 10000;
        let digits = if how & 1 == 1 { 7 } else { 15 };
        rounded_text(v, digits, (prec % 10000) as usize, how & 2 != 0)
    } else if prec == -4 {
        let f = v as f32;
        round_trip_text(format!("{f:e}"), format!("{f}"), 7)
    } else if prec == -3 {
        round_trip_text(format!("{v:e}"), format!("{v}"), 16)
    } else if prec == -2 {
        // N20: a `float`: the shortest text that round-trips as an f32
        // (`0.1f` is `0.1`, not its widened `0.10000000149011612`).
        let f = v as f32;
        if f != 0.0 && (f.abs() >= 1e16 || f.abs() < 1e-5) {
            format!("{f:e}").replace("e", "E")
        } else {
            format!("{f}")
        }
    } else if v != 0.0 && (v.abs() >= 1e16 || v.abs() < 1e-5) {
        format!("{v:e}").replace("e", "E")
    } else {
        format!("{v}")
    };
    let n = s.len().min(cap as usize);
    unsafe { core::ptr::copy_nonoverlapping(s.as_ptr(), buf, n) };
    n as i32
}

/// N37: `v` rounded to `digits` significant digits, then, half away from
/// zero, to `prec` decimals (upstream's NumberFormatter): `1.555` is `1.56`.
/// `exp`: as `1.56E+003`.
fn rounded_text(v: f64, digits: usize, prec: usize, exp: bool) -> String {
    let s = format!("{:.*e}", digits - 1, v.abs());
    let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
    let mut d: Vec<u8> = m.bytes().filter(|b| *b != b'.').map(|b| b - b'0').collect();
    // The digits before the point.
    let mut point = e.parse::<i64>().unwrap_or(0) + 1;
    let keep = if exp { prec as i64 + 1 } else { point + prec as i64 };
    if keep < d.len() as i64 {
        let up = keep >= 0 && d[keep as usize] >= 5;
        d.truncate(keep.max(0) as usize);
        if up {
            let mut i = d.len();
            loop {
                if i == 0 {
                    d.insert(0, 1);
                    point += 1;
                    break;
                }
                i -= 1;
                if d[i] < 9 {
                    d[i] += 1;
                    break;
                }
                d[i] = 0;
            }
        }
    }
    let at = |i: i64| if i >= 0 && (i as usize) < d.len() { (d[i as usize] + b'0') as char } else { '0' };
    let mut out = String::new();
    if v < 0.0 {
        out.push('-');
    }
    if exp {
        out.push(at(0));
        if prec > 0 {
            out.push('.');
            out.extend((1..=prec as i64).map(at));
        }
        let x = if v == 0.0 { 0 } else { point - 1 };
        out.push_str(&format!("E{}{:03}", if x < 0 { '-' } else { '+' }, x.abs()));
        return out;
    }
    if point <= 0 {
        out.push('0');
    } else {
        out.extend((0..point).map(at));
    }
    if prec > 0 {
        out.push('.');
        out.extend((0..prec as i64).map(|i| at(point + i)));
    }
    out
}

/// Parse `len` bytes at `p` (trimmed of ASCII whitespace) as a float into
/// `*out`. Returns 1 on success, 0 on malformed text.
///
/// # Safety
/// `p` must point to `len` readable bytes; `out` must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_f64_parse(p: *const u8, len: i32, out: *mut f64) -> i32 {
    if p.is_null() || len < 0 || out.is_null() {
        return 0;
    }
    let bytes = unsafe { core::slice::from_raw_parts(p, len as usize) };
    match core::str::from_utf8(bytes).ok().map(str::trim).and_then(|s| s.parse::<f64>().ok()) {
        Some(v) => {
            unsafe { *out = v };
            1
        }
        None => 0,
    }
}

/// [`newbf_f64_parse`] for a `float`: rounded once, from the text (N34; by
/// way of an f64 a decimal just past a midpoint rounded the wrong way).
///
/// # Safety
/// As [`newbf_f64_parse`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_f32_parse(p: *const u8, len: i32, out: *mut f64) -> i32 {
    if p.is_null() || len < 0 || out.is_null() {
        return 0;
    }
    let bytes = unsafe { core::slice::from_raw_parts(p, len as usize) };
    match core::str::from_utf8(bytes).ok().map(str::trim).and_then(|s| s.parse::<f32>().ok()) {
        Some(v) => {
            unsafe { *out = v as f64 };
            1
        }
        None => 0,
    }
}

/// Read one byte from standard input: `0..=255`, or `-1` at end of input
/// (or on a read error). Buffered (one process-wide stdin buffer).
#[unsafe(no_mangle)]
pub extern "C" fn newbf_console_read_byte() -> i32 {
    use std::io::Read;
    let mut b = [0u8; 1];
    loop {
        match std::io::stdin().lock().read(&mut b) {
            Ok(0) => return -1,
            Ok(_) => return b[0] as i32,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return -1,
        }
    }
}

/// N7: `(symbol, address)` for every runtime function the corlib calls
/// beyond `newbf_console_write`, so a JIT host binds them all as absolute
/// symbols in one loop (AOT links them from the staticlib).
pub fn corlib_seam_symbols() -> Vec<(&'static str, usize)> {
    let mut all = threads::symbols();
    all.extend([
        ("newbf_console_write_line", newbf_console_write_line as *const () as usize),
        ("newbf_f64_format", newbf_f64_format as *const () as usize),
        ("newbf_f64_parse", newbf_f64_parse as *const () as usize),
        ("newbf_f32_parse", newbf_f32_parse as *const () as usize),
        ("newbf_console_read_byte", newbf_console_read_byte as *const () as usize),
        ("newbf_file_open", newbf_file_open as *const () as usize),
        ("newbf_file_read", newbf_file_read as *const () as usize),
        ("newbf_file_write", newbf_file_write as *const () as usize),
        ("newbf_file_close", newbf_file_close as *const () as usize),
        ("newbf_path_kind", newbf_path_kind as *const () as usize),
        ("newbf_path_delete", newbf_path_delete as *const () as usize),
        ("newbf_path_move", newbf_path_move as *const () as usize),
        ("newbf_path_time", newbf_path_time as *const () as usize),
        ("newbf_path_readonly", newbf_path_readonly as *const () as usize),
        ("newbf_dir_enter", newbf_dir_enter as *const () as usize),
        ("newbf_dir_create", newbf_dir_create as *const () as usize),
        ("newbf_dir_open", newbf_dir_open as *const () as usize),
        ("newbf_dir_next", newbf_dir_next as *const () as usize),
        ("newbf_dir_close", newbf_dir_close as *const () as usize),
        ("newbf_program_arg", newbf_program_arg as *const () as usize),
        ("newbf_known_path", newbf_known_path as *const () as usize),
        ("newbf_tick_micros", newbf_tick_micros as *const () as usize),
        ("newbf_random_64", newbf_random_64 as *const () as usize),
        ("newbf_sleep_ms", newbf_sleep_ms as *const () as usize),
        ("newbf_console_write_error", newbf_console_write_error as *const () as usize),
        ("newbf_process_id", newbf_process_id as *const () as usize),
        ("newbf_file_open_as", newbf_file_open_as as *const () as usize),
        ("newbf_file_seek", newbf_file_seek as *const () as usize),
        ("newbf_file_size", newbf_file_size as *const () as usize),
        ("newbf_file_resize", newbf_file_resize as *const () as usize),
        ("newbf_env_get", newbf_env_get as *const () as usize),
        ("newbf_env_set", newbf_env_set as *const () as usize),
        ("newbf_env_entry", newbf_env_entry as *const () as usize),
        ("newbf_exit", newbf_exit as *const () as usize),
        ("newbf_socket_listen", newbf_socket_listen as *const () as usize),
        ("newbf_socket_connect", newbf_socket_connect as *const () as usize),
        ("newbf_socket_accept", newbf_socket_accept as *const () as usize),
        ("newbf_socket_blocking", newbf_socket_blocking as *const () as usize),
        ("newbf_socket_recv", newbf_socket_recv as *const () as usize),
        ("newbf_socket_send", newbf_socket_send as *const () as usize),
        ("newbf_socket_shutdown", newbf_socket_shutdown as *const () as usize),
        ("newbf_socket_port", newbf_socket_port as *const () as usize),
        ("newbf_socket_free", newbf_socket_free as *const () as usize),
        ("newbf_process_start", newbf_process_start as *const () as usize),
        ("newbf_process_stream", newbf_process_stream as *const () as usize),
        ("newbf_process_wait", newbf_process_wait as *const () as usize),
        ("newbf_process_kill", newbf_process_kill as *const () as usize),
        ("newbf_process_number", newbf_process_number as *const () as usize),
        ("newbf_process_free", newbf_process_free as *const () as usize),
        ("newbf_process_there", newbf_process_there as *const () as usize),
        ("newbf_clock_ticks", newbf_clock_ticks as *const () as usize),
        ("newbf_clock_offset", newbf_clock_offset as *const () as usize),
    ]);
    all
}

// ──────────────────────────────────────────────────────────────────── //
// N7: files and directories — the corlib's System.IO seam             //
// ──────────────────────────────────────────────────────────────────── //
//
// Through Rust std::fs, which is CreateFileW/ReadFile/FindFirstFileW on
// Windows and open(2)/read(2)/opendir(3) on POSIX: one seam, every OS call
// inside newbf-runtime (the corlib never names a libc function). Paths are
// (pointer, byte length) UTF-8; handles are opaque non-zero i64 (a leaked
// Box), 0 on failure. Errors map to small codes: -1 not found, -2 access
// denied, -3 other.

fn path_of(p: *const u8, len: i32) -> Option<std::path::PathBuf> {
    if p.is_null() || len < 0 {
        return None;
    }
    let bytes = unsafe { core::slice::from_raw_parts(p, len as usize) };
    core::str::from_utf8(bytes).ok().map(std::path::PathBuf::from)
}

fn io_code(e: &std::io::Error) -> i64 {
    match e.kind() {
        std::io::ErrorKind::NotFound => -1,
        std::io::ErrorKind::PermissionDenied => -2,
        _ => -3,
    }
}

/// Open a file: `mode` 0 read, 1 write (create/truncate), 2 append (create).
/// Returns a handle (> 0) or an error code (< 0).
///
/// # Safety
/// `p` must point to `len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_file_open(p: *const u8, len: i32, mode: i32) -> i64 {
    let Some(path) = path_of(p, len) else { return -3 };
    let mut o = std::fs::OpenOptions::new();
    match mode {
        0 => o.read(true),
        1 => o.write(true).create(true).truncate(true),
        _ => o.append(true).create(true),
    };
    match o.open(path) {
        Ok(f) => Box::into_raw(Box::new(f)) as i64,
        Err(e) => io_code(&e),
    }
}

/// N42: open a file as `mode` says (upstream's `FileMode`: 1 a new one, 2 an
/// empty one, 3 one that is there, 4 that or a new one, 5 one that is there,
/// emptied, 6 at its end), `access` 1 to read, 2 to write, 3 both.
///
/// # Safety
/// `p` must point to `len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_file_open_as(p: *const u8, len: i32, mode: i32, access: i32) -> i64 {
    let Some(path) = path_of(p, len) else { return -3 };
    let mut o = std::fs::OpenOptions::new();
    o.read(access & 1 != 0);
    if mode == 6 {
        o.append(true).create(true);
    } else {
        o.write(access & 2 != 0);
        match mode {
            1 => o.create_new(true),
            2 => o.create(true).truncate(true),
            4 => o.create(true),
            5 => o.truncate(true),
            _ => &mut o,
        };
    }
    match o.open(&path) {
        // (A directory opens on POSIX, and only its reads fail.)
        Ok(f) if f.metadata().is_ok_and(|m| m.is_dir()) => -2,
        Ok(f) => Box::into_raw(Box::new(f)) as i64,
        Err(e) => io_code(&e),
    }
}

/// N42: move to `to` from the file's start (`from` 0), from where it is (1) or
/// from its end (2): the new place, or < 0.
///
/// # Safety
/// `h` must come from `newbf_file_open` or `newbf_file_open_as`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_file_seek(h: i64, to: i64, from: i32) -> i64 {
    use std::io::{Seek, SeekFrom};
    if h <= 0 {
        return -3;
    }
    let mut f = unsafe { &*(h as *const std::fs::File) };
    let at = match from {
        0 if to < 0 => return -3,
        0 => SeekFrom::Start(to as u64),
        1 => SeekFrom::Current(to),
        _ => SeekFrom::End(to),
    };
    f.seek(at).map_or_else(|e| io_code(&e), |n| n as i64)
}

/// N42: the file's size, or < 0.
///
/// # Safety
/// `h` must come from `newbf_file_open` or `newbf_file_open_as`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_file_size(h: i64) -> i64 {
    if h <= 0 {
        return -3;
    }
    let f = unsafe { &*(h as *const std::fs::File) };
    f.metadata().map_or_else(|e| io_code(&e), |m| m.len() as i64)
}

/// N42: cut the file, or lengthen it with zeros, to `size`: 0, or < 0.
///
/// # Safety
/// `h` must come from `newbf_file_open` or `newbf_file_open_as`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_file_resize(h: i64, size: i64) -> i64 {
    if h <= 0 || size < 0 {
        return -3;
    }
    let f = unsafe { &*(h as *const std::fs::File) };
    f.set_len(size as u64).map_or_else(|e| io_code(&e), |()| 0)
}

/// Read up to `cap` bytes: the count read, 0 at end of file, < 0 on error.
///
/// # Safety
/// `h` must come from `newbf_file_open`; `buf` must hold `cap` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_file_read(h: i64, buf: *mut u8, cap: i32) -> i64 {
    use std::io::Read;
    if h <= 0 || buf.is_null() || cap <= 0 {
        return -3;
    }
    // `&File`, not `&mut`: two threads may use one file.
    let mut f = unsafe { &*(h as *const std::fs::File) };
    let dst = unsafe { core::slice::from_raw_parts_mut(buf, cap as usize) };
    loop {
        match f.read(dst) {
            Ok(n) => return n as i64,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return io_code(&e),
        }
    }
}

/// Write all `len` bytes: `len`, or < 0 on error.
///
/// # Safety
/// `h` must come from `newbf_file_open`; `buf` must hold `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_file_write(h: i64, buf: *const u8, len: i32) -> i64 {
    use std::io::Write;
    if h <= 0 || len < 0 || (buf.is_null() && len > 0) {
        return -3;
    }
    let mut f = unsafe { &*(h as *const std::fs::File) };
    let src = unsafe { core::slice::from_raw_parts(buf, len as usize) };
    match f.write_all(src) {
        Ok(()) => len as i64,
        Err(e) => io_code(&e),
    }
}

/// Close a file handle (flushes). Idempotent on 0.
///
/// # Safety
/// `h` must come from `newbf_file_open` and not be used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_file_close(h: i64) {
    if h > 0 {
        drop(unsafe { Box::from_raw(h as *mut std::fs::File) });
    }
}

/// 0 nothing there, 1 a file, 2 a directory.
///
/// # Safety
/// `p` must point to `len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_path_kind(p: *const u8, len: i32) -> i32 {
    match path_of(p, len).and_then(|pb| std::fs::metadata(pb).ok()) {
        Some(m) if m.is_dir() => 2,
        Some(_) => 1,
        None => 0,
    }
}

/// N47: whether nobody may write to a path: 0 or 1, or an error code; `set`
/// 0 or 1 makes it so first.
///
/// # Safety
/// `p` must point to `len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_path_readonly(p: *const u8, len: i32, set: i32) -> i64 {
    let Some(path) = path_of(p, len) else { return -3 };
    let of = || -> std::io::Result<i64> {
        let mut mode = std::fs::metadata(&path)?.permissions();
        if set >= 0 && mode.readonly() != (set != 0) {
            #[cfg(unix)]
            {
                // (For the owner alone: `set_readonly(false)` is for everybody.)
                use std::os::unix::fs::PermissionsExt;
                mode.set_mode(if set != 0 { mode.mode() & !0o222 } else { mode.mode() | 0o200 });
            }
            #[cfg(not(unix))]
            mode.set_readonly(set != 0);
            std::fs::set_permissions(&path, mode.clone())?;
        }
        Ok(i64::from(mode.readonly()))
    };
    of().unwrap_or_else(|e| io_code(&e))
}

/// N47: make a directory the current one: 0, or an error code.
///
/// # Safety
/// `p` must point to `len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_dir_enter(p: *const u8, len: i32) -> i64 {
    let Some(path) = path_of(p, len) else { return -3 };
    std::env::set_current_dir(path).map_or_else(|e| io_code(&e), |()| 0)
}

/// Delete a file (`dir == 0`) or an empty directory: 0, or an error code.
///
/// # Safety
/// `p` must point to `len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_path_delete(p: *const u8, len: i32, dir: i32) -> i64 {
    let Some(path) = path_of(p, len) else { return -3 };
    let r = if dir != 0 { std::fs::remove_dir(path) } else { std::fs::remove_file(path) };
    match r {
        Ok(()) => 0,
        Err(e) => io_code(&e),
    }
}

/// Give a file or a directory another name, over a file that has it: 0, or an
/// error code. From one file system to another a file is copied.
///
/// # Safety
/// `from` must point to `from_len` readable bytes and `to` to `to_len`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_path_move(from: *const u8, from_len: i32, to: *const u8, to_len: i32) -> i64 {
    let (Some(from), Some(to)) = (path_of(from, from_len), path_of(to, to_len)) else { return -3 };
    let mut r = std::fs::rename(&from, &to);
    if matches!(&r, Err(e) if e.kind() == std::io::ErrorKind::CrossesDevices) && from.is_file() {
        r = std::fs::copy(&from, &to).and_then(|_| std::fs::remove_file(&from));
    }
    match r {
        Ok(()) => 0,
        Err(e) => io_code(&e),
    }
}

/// When the file or directory was last written, in ticks of 100 ns from the
/// year 1 (UTC), or -1.
///
/// # Safety
/// `p` must point to `len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_path_time(p: *const u8, len: i32) -> i64 {
    let time = path_of(p, len).and_then(|pb| std::fs::metadata(pb).ok()).and_then(|m| m.modified().ok());
    let Some(since) = time.and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()) else { return -1 };
    UNIX_EPOCH_SECONDS * 10_000_000 + (since.as_nanos() / 100) as i64
}

/// Create a directory and any missing parents: 0, or an error code.
///
/// # Safety
/// `p` must point to `len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_dir_create(p: *const u8, len: i32) -> i64 {
    let Some(path) = path_of(p, len) else { return -3 };
    match std::fs::create_dir_all(path) {
        Ok(()) => 0,
        Err(e) => io_code(&e),
    }
}

/// Start listing a directory: a handle (> 0) or an error code (< 0).
///
/// # Safety
/// `p` must point to `len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_dir_open(p: *const u8, len: i32) -> i64 {
    let Some(path) = path_of(p, len) else { return -3 };
    match std::fs::read_dir(path) {
        Ok(rd) => Box::into_raw(Box::new(rd)) as i64,
        Err(e) => io_code(&e),
    }
}

/// The next entry's file name into `buf`: its byte length, or -1 when done.
/// `*is_dir` is set to 1 for a directory. A name longer than `cap` is
/// truncated (the caller passes a generous buffer).
///
/// # Safety
/// `h` must come from `newbf_dir_open`; `buf` must hold `cap` bytes and
/// `is_dir` must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_dir_next(h: i64, buf: *mut u8, cap: i32, is_dir: *mut i32) -> i32 {
    if h <= 0 || buf.is_null() || cap <= 0 {
        return -1;
    }
    let rd = unsafe { &mut *(h as *mut std::fs::ReadDir) };
    for ent in rd.by_ref() {
        let Ok(ent) = ent else { continue };
        let name = ent.file_name();
        let name = name.to_string_lossy();
        let n = name.len().min(cap as usize);
        unsafe { core::ptr::copy_nonoverlapping(name.as_ptr(), buf, n) };
        if !is_dir.is_null() {
            let d = ent.file_type().map(|t| t.is_dir()).unwrap_or(false);
            unsafe { *is_dir = d as i32 };
        }
        return n as i32;
    }
    -1
}

/// End a directory listing. Idempotent on 0.
///
/// # Safety
/// `h` must come from `newbf_dir_open` and not be used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_dir_close(h: i64) {
    if h > 0 {
        drop(unsafe { Box::from_raw(h as *mut std::fs::ReadDir) });
    }
}

/// Into `buf`, its byte length returned: 0 the OS temp directory (`$TMPDIR` or
/// `/tmp`; `GetTempPathW` on Windows) with a trailing separator, 1 the current
/// directory, 2 the running program's file.
///
/// # Safety
/// `buf` must hold `cap` writable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_known_path(which: i32, buf: *mut u8, cap: i32) -> i32 {
    if buf.is_null() || cap <= 0 {
        return 0;
    }
    let path = match which {
        0 => std::env::temp_dir(),
        1 => std::env::current_dir().unwrap_or_default(),
        _ => std::env::current_exe().unwrap_or_default(),
    };
    let mut s = path.to_string_lossy().into_owned();
    if which == 0 && !s.ends_with('/') && !s.ends_with('\\') {
        s.push(std::path::MAIN_SEPARATOR);
    }
    let n = s.len().min(cap as usize);
    unsafe { core::ptr::copy_nonoverlapping(s.as_ptr(), buf, n) };
    n as i32
}

static PROGRAM_ARGS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();

/// N38: the arguments of the program a JIT host runs (not the host's own).
pub fn set_program_args(args: Vec<String>) {
    let _ = PROGRAM_ARGS.set(args);
}

/// The process's command line, its own name first. A compiled program starts in
/// the C `main` the compiler made, not in Rust's. Rust's std then knows the
/// arguments on macOS, Windows and glibc, but not in a static musl program, where
/// its list is empty; Linux has them in /proc.
fn command_line() -> Vec<String> {
    let args: Vec<String> = std::env::args_os().map(|a| a.to_string_lossy().into_owned()).collect();
    #[cfg(target_os = "linux")]
    if args.is_empty() {
        if let Ok(line) = std::fs::read("/proc/self/cmdline") {
            return split_command_line(&line);
        }
    }
    args
}

/// /proc/self/cmdline's words: each is ended by a NUL, so an empty one counts.
#[cfg(any(target_os = "linux", test))]
fn split_command_line(line: &[u8]) -> Vec<String> {
    let mut words: Vec<String> = line.split(|&b| b == 0).map(|w| String::from_utf8_lossy(w).into_owned()).collect();
    words.pop();
    words
}

#[cfg(test)]
#[test]
fn a_command_line_keeps_its_empty_words() {
    assert_eq!(split_command_line(b"prog\0one\02 x\0\0"), ["prog", "one", "2 x", ""]);
    assert_eq!(split_command_line(b"prog\0"), ["prog"]);
}

/// N38: the program's argument `index` (its own name is not one): its length
/// in bytes, as many of which as `cap` allows are put in `buf`; -1 past the
/// last.
///
/// # Safety
/// `buf` must hold `cap` bytes, or be null with a `cap` of 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_program_arg(index: i32, buf: *mut u8, cap: i32) -> i32 {
    let args = PROGRAM_ARGS
        .get_or_init(|| command_line().into_iter().skip(1).collect());
    let Some(a) = usize::try_from(index).ok().and_then(|i| args.get(i)) else { return -1 };
    let n = a.len().min(cap.max(0) as usize);
    if !buf.is_null() {
        unsafe { core::ptr::copy_nonoverlapping(a.as_ptr(), buf, n) };
    }
    a.len() as i32
}

/// N38: microseconds of a clock that only goes forward.
#[unsafe(no_mangle)]
pub extern "C" fn newbf_tick_micros() -> i64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    // Not 0 at the first call: a program may take it for "not started".
    START.get_or_init(std::time::Instant::now).elapsed().as_micros() as i64 + std::process::id() as i64 * 1000 + 1
}

/// N44: 64 bits that no other call gives (the system's random keys of a
/// `HashMap`, hashed).
#[unsafe(no_mangle)]
pub extern "C" fn newbf_random_64() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_i64(newbf_tick_micros());
    h.finish()
}

#[unsafe(no_mangle)]
pub extern "C" fn newbf_sleep_ms(ms: i32) {
    std::thread::sleep(std::time::Duration::from_millis(ms.max(0) as u64));
}

/// N38: write to standard error.
///
/// # Safety
/// `buf` must hold `len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_console_write_error(buf: *const u8, len: i32) {
    use std::io::Write;
    if !buf.is_null() && len > 0 {
        let _ = std::io::stderr().write_all(unsafe { core::slice::from_raw_parts(buf, len as usize) });
    }
}

fn text_of(p: *const u8, len: i32) -> Option<String> {
    path_of(p, len).and_then(|p| p.into_os_string().into_string().ok())
}

/// As `newbf_program_arg` gives a text: its whole length, what fits in `buf`.
unsafe fn put_text(t: &str, buf: *mut u8, cap: i32) -> i32 {
    let n = t.len().min(cap.max(0) as usize);
    if !buf.is_null() {
        unsafe { core::ptr::copy_nonoverlapping(t.as_ptr(), buf, n) };
    }
    t.len() as i32
}

/// Reading and changing the environment at once from two threads is an error
/// in C; here they wait for each other.
static ENVIRONMENT: std::sync::RwLock<()> = std::sync::RwLock::new(());

/// N42: the environment variable of this name: its length, as much of it as
/// `cap` allows in `buf`; -1 where there is none.
///
/// # Safety
/// `p` must point to `len` readable bytes, `buf` to `cap` writable ones (or be null).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_env_get(p: *const u8, len: i32, buf: *mut u8, cap: i32) -> i32 {
    let Some(name) = text_of(p, len).filter(|n| !n.is_empty() && !n.contains(['=', '\0'])) else { return -1 };
    let _held = ENVIRONMENT.read();
    match std::env::var_os(name) {
        Some(v) => unsafe { put_text(&v.to_string_lossy(), buf, cap) },
        None => -1,
    }
}

/// N42: set the variable for this process and those it starts: 0, or -1.
///
/// # Safety
/// Both pairs must be readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_env_set(p: *const u8, len: i32, v: *const u8, vlen: i32) -> i32 {
    let (Some(name), Some(value)) = (text_of(p, len), text_of(v, vlen)) else { return -1 };
    if name.is_empty() || name.contains(['=', '\0']) || value.contains('\0') {
        return -1;
    }
    let _held = ENVIRONMENT.write();
    unsafe { std::env::set_var(name, value) };
    0
}

/// N42: the variable `index` as `NAME=value`: its length; -1 past the last.
///
/// # Safety
/// `buf` must hold `cap` bytes, or be null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_env_entry(index: i32, buf: *mut u8, cap: i32) -> i32 {
    let _held = ENVIRONMENT.read();
    let Some((k, v)) = usize::try_from(index).ok().and_then(|i| std::env::vars_os().nth(i)) else { return -1 };
    unsafe { put_text(&format!("{}={}", k.to_string_lossy(), v.to_string_lossy()), buf, cap) }
}

/// N42: end the program at once (no destructor of a static runs).
#[unsafe(no_mangle)]
pub extern "C" fn newbf_exit(code: i32) {
    use std::io::Write;
    let _ = std::io::stdout().flush();
    std::process::exit(code)
}

/// Seconds from the first day of the year 1 to that of 1970.
const UNIX_EPOCH_SECONDS: i64 = 62_135_596_800;

/// N42: the time of day, UTC, in ten millionths of a second since the first
/// day of the year 1 (`DateTime.Ticks`).
#[unsafe(no_mangle)]
pub extern "C" fn newbf_clock_ticks() -> i64 {
    let since = match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
        Ok(d) => (d.as_nanos() / 100) as i64,
        Err(e) => -((e.duration().as_nanos() / 100) as i64),
    };
    UNIX_EPOCH_SECONDS * 10_000_000 + since
}

/// N42: how many seconds the local time is ahead of UTC at `ticks` (which are
/// UTC).
#[unsafe(no_mangle)]
pub extern "C" fn newbf_clock_offset(ticks: i64) -> i32 {
    local_offset(ticks.div_euclid(10_000_000) - UNIX_EPOCH_SECONDS)
}

#[cfg(unix)]
fn local_offset(unix: i64) -> i32 {
    // (The same on macOS, glibc and musl.)
    #[repr(C)]
    struct Tm {
        fields: [i32; 9],
        gmtoff: core::ffi::c_long,
        zone: *const u8,
        spare: [u64; 4],
    }
    unsafe extern "C" {
        fn localtime_r(t: *const i64, out: *mut Tm) -> *mut Tm;
    }
    let mut tm = Tm { fields: [0; 9], gmtoff: 0, zone: core::ptr::null(), spare: [0; 4] };
    let got = unsafe { localtime_r(&unix, &mut tm) };
    if got.is_null() { 0 } else { tm.gmtoff as i32 }
}

/// (Windows tells it another way, which is not written yet.)
#[cfg(not(unix))]
fn local_offset(_unix: i64) -> i32 {
    0
}

#[cfg(test)]
#[test]
fn the_clock_goes_on_from_the_year_one() {
    let t = newbf_clock_ticks();
    // Between 2025 and 2200.
    assert!((638_712_864_000_000_000..694_156_000_000_000_000).contains(&t), "{t}");
    assert!(newbf_clock_offset(t).abs() <= 15 * 3600);
}

/// The current process id.
#[unsafe(no_mangle)]
pub extern "C" fn newbf_process_id() -> i32 {
    std::process::id() as i32
}
