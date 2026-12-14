//! Signal-safe Win64 crash-dump handler.
//!
//! NewBF is a Windows app that crashes while it's being built (MANIFESTO
//! core decision 16), so a fault should print a useful dump rather than die
//! silently. Modeled on NewOpenDylan's `nod-runtime/crash_dump.rs` — the
//! portfolio's battle-tested handler — but the domain-state section reports
//! the **manual-memory guard** (live allocations, last free site for
//! use-after-free correlation) instead of GC metrics, since NewBF has no GC.
//!
//! ## Signal-safety
//! These handlers can fire mid-allocation or with the heap corrupted, so
//! they take **no lock and allocate nothing**: a fixed [`StackBuf`] formats
//! the text and raw `WriteFile`/`GetStdHandle` (or `write(2)`) push it to
//! stderr, bypassing `std`'s buffered, lock-taking I/O.
//!
//! ## Layering (Windows)
//!   - a Rust **panic hook** (chains the previous hook);
//!   - `SetUnhandledExceptionFilter` — last-chance, for access violations,
//!     `trap`/`ud2` (illegal instruction), int divide-by-zero, etc. Returns
//!     `CONTINUE_SEARCH` so WER / a JIT debugger still gets a turn;
//!   - a first-chance **VEH for stack overflow** plus
//!     `SetThreadStackGuarantee`, because `STATUS_STACK_OVERFLOW` leaves no
//!     stack for the unhandled filter to run on (NOD's GAP-010: otherwise the
//!     process dies silently).
//!
//! JIT'd code's `.pdata` is registered with `RtlAddFunctionTable` (see
//! `newbf-llvm/jit_mm.rs`), so a later symbolicating `StackWalk64` layer can
//! walk through JIT frames; this first cut reports fault + domain state.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};

// ──────────────────────────────────────────────────────────────────── //
// Memory-guard shadow state                                            //
// ──────────────────────────────────────────────────────────────────── //
//
// The debug memory guard (stomp allocator, Sprints 09–11) publishes its
// live counts here so a crash dump can show heap state without touching the
// (possibly corrupt) allocator. Until then these read zero and the dump
// prints "(memory guard not installed)".

static GUARD_INSTALLED: AtomicBool = AtomicBool::new(false);
static LIVE_ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE_BYTES: AtomicU64 = AtomicU64::new(0);
static TOTAL_ALLOCS: AtomicU64 = AtomicU64::new(0);
static TOTAL_FREES: AtomicU64 = AtomicU64::new(0);
/// Address of the most recent free, for use-after-free correlation hints.
static LAST_FREE_ADDR: AtomicU64 = AtomicU64::new(0);

/// Called once by the memory guard at startup so the dump can distinguish
/// "no allocations yet" from "guard not present".
pub fn note_memory_guard_installed() {
    GUARD_INSTALLED.store(true, Ordering::Relaxed);
}

/// Publish current heap counts (cheap relaxed stores; call from the guard's
/// alloc/free fast path or periodically).
pub fn update_guard_metrics(
    live_allocs: u64,
    live_bytes: u64,
    total_allocs: u64,
    total_frees: u64,
) {
    LIVE_ALLOCS.store(live_allocs, Ordering::Relaxed);
    LIVE_BYTES.store(live_bytes, Ordering::Relaxed);
    TOTAL_ALLOCS.store(total_allocs, Ordering::Relaxed);
    TOTAL_FREES.store(total_frees, Ordering::Relaxed);
}

/// Record the most recent freed address (use-after-free correlation hook).
pub fn note_free(addr: usize) {
    LAST_FREE_ADDR.store(addr as u64, Ordering::Relaxed);
}

// ── Quarantined-range ring (use-after-free naming) ──────────────────── //
//
// Every first free under the stomp guard publishes its quarantined page range
// and allocation site here (relaxed atomics, no lock). A fault handler that
// sees an address inside one of these ranges knows it is a use-after-free and
// can name the `new` that made the object — without touching the guard's
// (possibly held) mutex. A fixed ring: very old frees fall out, which only
// costs the name, never correctness.

const QRING: usize = 256;

/// The ring itself. One global instance ([`QUARANTINE`]) serves the guard and
/// the fault handler; tests build their own so concurrently running guard
/// tests (which publish and clear ranges) cannot disturb them.
struct QRing {
    next: AtomicUsize,
    base: [AtomicUsize; QRING],
    len: [AtomicUsize; QRING],
    /// `site_id + 1`; 0 = no recorded site.
    site: [AtomicU32; QRING],
}

impl QRing {
    const fn new() -> Self {
        Self {
            next: AtomicUsize::new(0),
            base: [const { AtomicUsize::new(0) }; QRING],
            len: [const { AtomicUsize::new(0) }; QRING],
            site: [const { AtomicU32::new(0) }; QRING],
        }
    }

    fn note(&self, base: usize, bytes: usize, site: Option<u32>) {
        let i = self.next.fetch_add(1, Ordering::Relaxed) % QRING;
        // N41: one order for all threads, so that a reader who finds the same
        // length and base twice has read the site that goes with them.
        self.len[i].store(0, Ordering::SeqCst);
        self.base[i].store(base, Ordering::SeqCst);
        self.site[i].store(site.map_or(0, |s| s.wrapping_add(1)), Ordering::SeqCst);
        self.len[i].store(bytes, Ordering::SeqCst);
    }

    fn clear(&self) {
        for l in &self.len {
            l.store(0, Ordering::Release);
        }
    }

    /// If `addr` lies in a recently quarantined range, return
    /// `(range base, Some(site_id) | None)`. Signal-safe.
    fn containing(&self, addr: usize) -> Option<(usize, Option<u32>)> {
        for i in 0..QRING {
            let len = self.len[i].load(Ordering::SeqCst);
            if len == 0 {
                continue;
            }
            let base = self.base[i].load(Ordering::SeqCst);
            if addr >= base && addr - base < len {
                let site = self.site[i].load(Ordering::SeqCst);
                if self.len[i].load(Ordering::SeqCst) != len || self.base[i].load(Ordering::SeqCst) != base {
                    continue;
                }
                return Some((base, site.checked_sub(1)));
            }
        }
        None
    }
}

static QUARANTINE: QRing = QRing::new();

/// Record a quarantined range `[base, base+bytes)` freed from an allocation
/// made at `site` (memory guard → fault handler).
pub(crate) fn note_quarantined(base: usize, bytes: usize, site: Option<u32>) {
    QUARANTINE.note(base, bytes, site);
}

/// Forget every quarantined range (the guard released them on reset).
pub(crate) fn clear_quarantined() {
    QUARANTINE.clear();
}

/// Describe a faulting data address for the dump: a use-after-free (naming the
/// allocation site when known) or nothing. Signal-safe.
fn write_fault_target<const N: usize>(ctx: &mut StackBuf<N>, addr: usize) {
    write_fault_target_in(&QUARANTINE, ctx, addr);
}

fn write_fault_target_in<const N: usize>(ring: &QRing, ctx: &mut StackBuf<N>, addr: usize) {
    use core::fmt::Write as _;
    if let Some((_base, site)) = ring.containing(addr) {
        let _ = write!(ctx, "\n  use-after-free       : {addr:#018x} is in a freed (quarantined) object");
        if let Some(site) = site {
            let _ = write!(ctx, "\n  allocated at         : ");
            if !crate::guard::sites::write_site(ctx, site) {
                let _ = write!(ctx, "site #{site}");
            }
        }
    }
}

// ──────────────────────────────────────────────────────────────────── //
// No-alloc stack formatter                                             //
// ──────────────────────────────────────────────────────────────────── //

/// Fixed-capacity buffer implementing `fmt::Write` with no heap. Excess
/// bytes beyond `N` are dropped.
struct StackBuf<const N: usize> {
    buf: [u8; N],
    len: usize,
}

impl<const N: usize> StackBuf<N> {
    const fn new() -> Self {
        Self {
            buf: [0u8; N],
            len: 0,
        }
    }

    fn as_bytes(&self) -> &[u8] {
        &self.buf[..self.len]
    }

    fn as_str(&self) -> &str {
        // SAFETY: only ever written from `&str` slices → always valid UTF-8.
        unsafe { core::str::from_utf8_unchecked(self.as_bytes()) }
    }
}

impl<const N: usize> core::fmt::Write for StackBuf<N> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let bytes = s.as_bytes();
        let to_copy = bytes.len().min(N - self.len);
        self.buf[self.len..self.len + to_copy].copy_from_slice(&bytes[..to_copy]);
        self.len += to_copy;
        Ok(())
    }
}

// ──────────────────────────────────────────────────────────────────── //
// Dump writer                                                          //
// ──────────────────────────────────────────────────────────────────── //

/// A consistent read of the memory-guard counters, or `None` when the guard
/// is not installed.
#[derive(Clone, Copy)]
struct GuardSnapshot {
    live_allocs: u64,
    live_bytes: u64,
    total_allocs: u64,
    total_frees: u64,
    last_free: u64,
}

fn guard_snapshot() -> Option<GuardSnapshot> {
    if !GUARD_INSTALLED.load(Ordering::Relaxed) {
        return None;
    }
    Some(GuardSnapshot {
        live_allocs: LIVE_ALLOCS.load(Ordering::Relaxed),
        live_bytes: LIVE_BYTES.load(Ordering::Relaxed),
        total_allocs: TOTAL_ALLOCS.load(Ordering::Relaxed),
        total_frees: TOTAL_FREES.load(Ordering::Relaxed),
        last_free: LAST_FREE_ADDR.load(Ordering::Relaxed),
    })
}

/// Format the dump body into `buf`. Pure (no I/O, no globals) so it is
/// deterministically unit-testable; the live path passes [`guard_snapshot`].
fn format_dump<const N: usize>(
    buf: &mut StackBuf<N>,
    exception_info: &str,
    guard: Option<GuardSnapshot>,
) {
    use core::fmt::Write as _;

    let _ = write!(
        buf,
        "\n\
         ============================================================\n\
         === NEWBF CRASH DUMP =======================================\n\
         ============================================================\n"
    );
    if !exception_info.is_empty() {
        let _ = writeln!(buf, "  exception            : {exception_info}");
    }
    let build = if cfg!(debug_assertions) {
        "debug (memory guard active)"
    } else {
        "release (memory guard stripped)"
    };
    let _ = writeln!(buf, "  build                : {build}");
    let _ = write!(
        buf,
        "------------------------------------------------------------\n\
         MEMORY GUARD\n"
    );
    match guard {
        Some(g) => {
            let _ = write!(
                buf,
                concat!(
                    "  live allocations     : {}\n",
                    "  live bytes           : {}\n",
                    "  total allocations    : {}\n",
                    "  total frees          : {}\n",
                    "  last freed address   : {:#018x}\n",
                ),
                g.live_allocs, g.live_bytes, g.total_allocs, g.total_frees, g.last_free,
            );
        }
        None => {
            let _ = writeln!(buf, "  (memory guard not installed)");
        }
    }
    let _ = write!(
        buf,
        "============================================================\n\n"
    );
}

/// Write the crash dump to stderr. Signal-safe: no heap, no locks.
/// N41: what a fault from here on is, in place of a crash dump: the compiler
/// runs a program's `[Comptime]` methods in its own process, and one that
/// faults is an error in the program. `None` for an ordinary crash.
pub fn set_fault_message(m: Option<String>) {
    install_crash_handler();
    let new = m.map_or(core::ptr::null_mut(), |m| Box::into_raw(Box::new(m)));
    let mut since = FAULT_SINCE.lock().unwrap_or_else(|e| e.into_inner());
    *since = std::time::Instant::now();
    let old = FAULT_MESSAGE.swap(new, core::sync::atomic::Ordering::SeqCst);
    if !old.is_null() {
        // SAFETY: made by `Box::into_raw` above, and no longer reachable.
        drop(unsafe { Box::from_raw(old) });
    }
}

/// When `FAULT_MESSAGE` was last set. (Held while it changes; a fault, which
/// may take no lock, does without.)
static FAULT_SINCE: std::sync::LazyLock<std::sync::Mutex<std::time::Instant>> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(std::time::Instant::now()));

/// N47: from here on, a method of the program that the compiler runs and that
/// goes on for longer than `limit` ends the process as a fault does.
pub fn limit_comptime(limit: std::time::Duration) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(std::time::Duration::from_millis(100));
            let since = FAULT_SINCE.lock().unwrap_or_else(|e| e.into_inner());
            if since.elapsed() > limit && runs_comptime() {
                end_with_fault_message("it did not end in time");
            }
        }
    });
}

static FAULT_MESSAGE: core::sync::atomic::AtomicPtr<String> = core::sync::atomic::AtomicPtr::new(core::ptr::null_mut());

/// Whether the compiler is running a method of the program.
pub(crate) fn runs_comptime() -> bool {
    !FAULT_MESSAGE.load(core::sync::atomic::Ordering::SeqCst).is_null()
}

/// Ends the process with the message set, if one is. `why` says what the
/// fault was.
fn end_with_fault_message(why: &str) {
    use core::fmt::Write as _;
    let m = FAULT_MESSAGE.load(core::sync::atomic::Ordering::SeqCst);
    if m.is_null() {
        return;
    }
    let mut buf = StackBuf::<1024>::new();
    // SAFETY: set by `set_fault_message`, which the faulting code is within.
    let _ = writeln!(buf, "{}: {why}", unsafe { &*m });
    write_bytes_to_stderr(buf.as_bytes());
    #[cfg(unix)]
    // SAFETY: ends the process at once, as a signal handler may.
    unsafe {
        libc::_exit(1)
    };
    #[cfg(not(unix))]
    std::process::exit(1);
}

/// What a fault at `addr` was, for a `[Comptime]` method's error.
fn why_fault(addr: usize) -> &'static str {
    if addr < 0x10000 {
        "a null pointer, or a fatal error (its message comes first)"
    } else {
        "a bad address, or calls without end"
    }
}

fn write_crash_dump(exception_info: &str) {
    let mut buf = StackBuf::<4096>::new();
    format_dump(&mut buf, exception_info, guard_snapshot());
    write_bytes_to_stderr(buf.as_bytes());
}

#[cfg(windows)]
fn write_bytes_to_stderr(bytes: &[u8]) {
    // Stable kernel32 exports; declared directly to avoid a windows-sys dep.
    unsafe extern "system" {
        fn GetStdHandle(nStdHandle: u32) -> *mut core::ffi::c_void;
        fn WriteFile(
            hFile: *mut core::ffi::c_void,
            lpBuffer: *const core::ffi::c_void,
            nNumberOfBytesToWrite: u32,
            lpNumberOfBytesWritten: *mut u32,
            lpOverlapped: *mut core::ffi::c_void,
        ) -> i32;
    }
    const STD_ERROR_HANDLE: u32 = 0xFFFF_FFF4; // (DWORD)-12
    if bytes.is_empty() {
        return;
    }
    unsafe {
        let handle = GetStdHandle(STD_ERROR_HANDLE);
        if handle.is_null() || handle as isize == -1 {
            return;
        }
        let mut written = 0u32;
        WriteFile(
            handle,
            bytes.as_ptr().cast(),
            bytes.len().min(u32::MAX as usize) as u32,
            &mut written,
            core::ptr::null_mut(),
        );
    }
}

#[cfg(unix)]
fn write_bytes_to_stderr(bytes: &[u8]) {
    // write(2) is async-signal-safe; std's stderr would take a lock.
    let mut off = 0usize;
    while off < bytes.len() {
        // SAFETY: a valid slice; fd 2 is stderr.
        let n = unsafe {
            libc::write(2, bytes[off..].as_ptr().cast(), bytes.len() - off)
        };
        if n <= 0 {
            return;
        }
        off += n as usize;
    }
}

// ──────────────────────────────────────────────────────────────────── //
// Installation                                                         //
// ──────────────────────────────────────────────────────────────────── //

/// Install the crash-dump handlers. Idempotent (installs at most once per
/// process). Call early from runtime init / the JIT bootstrap.
pub fn install_crash_handler() {
    static INSTALLED: OnceLock<()> = OnceLock::new();
    INSTALLED.get_or_init(|| {
        install_panic_hook();
        #[cfg(windows)]
        {
            install_seh_filter();
            install_stack_overflow_handler();
        }
        #[cfg(unix)]
        posix::install_signal_handlers();
    });
}

/// C-ABI entry so JIT'd/AOT'd bootstrap code can install the handler.
#[unsafe(no_mangle)]
pub extern "C" fn newbf_install_crash_handler() {
    install_crash_handler();
}

fn install_panic_hook() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let mut ctx = StackBuf::<512>::new();
        use core::fmt::Write as _;
        match info.location() {
            Some(loc) => {
                let _ = write!(
                    ctx,
                    "Rust panic at {}:{}:{}",
                    loc.file(),
                    loc.line(),
                    loc.column()
                );
            }
            None => {
                let _ = write!(ctx, "Rust panic (no location)");
            }
        }
        write_crash_dump(ctx.as_str());
        #[cfg(windows)]
        write_backtrace_to_stderr();
        prev(info);
    }));
}

// ── POSIX signals ─────────────────────────────────────────────────── //
//
// The POSIX twin of the SEH filter: SIGSEGV/SIGBUS/SIGILL/SIGFPE/SIGTRAP run
// a handler on an alternate signal stack (so a stack overflow is still
// reportable) that writes the same dump — naming a use-after-free's
// allocation site when the faulting address is in a quarantined guard range —
// then restores the previously installed action (Rust's own stack-overflow
// handler, or the default) and returns. The faulting instruction re-executes
// and the process dies with the original signal, exactly as an unhandled SEH
// exception falls through to WER.

#[cfg(unix)]
pub(crate) use posix::ThreadSignalStack;

/// N41: the stack kept back so that a thread's overflow can be reported.
#[cfg(windows)]
pub(crate) struct ThreadSignalStack;

#[cfg(windows)]
impl ThreadSignalStack {
    pub(crate) fn new() -> Self {
        ensure_stack_overflow_reserve_this_thread();
        Self
    }
}

#[cfg(unix)]
mod posix {
    use super::{StackBuf, end_with_fault_message, why_fault, write_crash_dump, write_fault_target};
    use std::sync::atomic::{AtomicUsize, Ordering};

    const SIGNALS: [libc::c_int; 5] =
        [libc::SIGSEGV, libc::SIGBUS, libc::SIGILL, libc::SIGFPE, libc::SIGTRAP];

    /// Previous actions, restored before returning from the handler. Written
    /// once at install time (before any handler can run), read in the handler.
    static mut PREV: [core::mem::MaybeUninit<libc::sigaction>; 5] =
        [const { core::mem::MaybeUninit::uninit() }; 5];
    /// The thread that reports its fault (its `pthread_self`), or 0.
    static REPORTING: AtomicUsize = AtomicUsize::new(0);

    const ALT_STACK_SIZE: usize = 64 * 1024;

    /// Give the calling thread an alternate signal stack if it has none.
    /// (Rust's runtime already does this for threads it starts; this covers
    /// foreign threads and makes the handler independent of that detail.)
    pub(super) fn ensure_alt_stack_this_thread() {
        // SAFETY: querying + installing a sigaltstack for this thread; the
        // stack is deliberately leaked (it must outlive the thread's signals).
        unsafe {
            let mut cur: libc::stack_t = core::mem::zeroed();
            if libc::sigaltstack(core::ptr::null(), &mut cur) == 0
                && cur.ss_flags & libc::SS_DISABLE == 0
            {
                return;
            }
            let mem = Box::leak(vec![0u8; ALT_STACK_SIZE].into_boxed_slice());
            let st = libc::stack_t {
                ss_sp: mem.as_mut_ptr().cast(),
                ss_flags: 0,
                ss_size: ALT_STACK_SIZE,
            };
            libc::sigaltstack(&st, core::ptr::null_mut());
        }
    }

    /// N41: the same for a thread that the program starts, given back when the
    /// thread is done.
    pub(crate) struct ThreadSignalStack(Option<Box<[u8]>>);

    impl ThreadSignalStack {
        pub(crate) fn new() -> Self {
            // SAFETY: as above; the memory lives until `drop` takes it away.
            unsafe {
                let mut cur: libc::stack_t = core::mem::zeroed();
                if libc::sigaltstack(core::ptr::null(), &mut cur) == 0 && cur.ss_flags & libc::SS_DISABLE == 0 {
                    return Self(None);
                }
                let mut mem = vec![0u8; ALT_STACK_SIZE].into_boxed_slice();
                let st = libc::stack_t { ss_sp: mem.as_mut_ptr().cast(), ss_flags: 0, ss_size: ALT_STACK_SIZE };
                libc::sigaltstack(&st, core::ptr::null_mut());
                Self(Some(mem))
            }
        }
    }

    impl Drop for ThreadSignalStack {
        fn drop(&mut self) {
            if self.0.is_some() {
                let st = libc::stack_t {
                    ss_sp: core::ptr::null_mut(),
                    ss_flags: libc::SS_DISABLE,
                    ss_size: ALT_STACK_SIZE,
                };
                // SAFETY: no handler runs on it: this is ordinary code.
                unsafe { libc::sigaltstack(&st, core::ptr::null_mut()) };
            }
        }
    }

    pub(super) fn install_signal_handlers() {
        ensure_alt_stack_this_thread();
        // SAFETY: plain sigaction installation; PREV is filled before the new
        // handler is live for that signal.
        unsafe {
            for (i, &sig) in SIGNALS.iter().enumerate() {
                let mut sa: libc::sigaction = core::mem::zeroed();
                sa.sa_sigaction = handler as *const () as usize;
                sa.sa_flags = libc::SA_SIGINFO | libc::SA_ONSTACK;
                libc::sigemptyset(&mut sa.sa_mask);
                let prev = &raw mut PREV[i];
                libc::sigaction(sig, &sa, (*prev).as_mut_ptr());
            }
        }
    }

    fn signal_name(sig: libc::c_int) -> &'static str {
        match sig {
            libc::SIGSEGV => "SIGSEGV (access violation)",
            libc::SIGBUS => "SIGBUS (access violation)",
            libc::SIGILL => "SIGILL (illegal instruction / trap)",
            libc::SIGFPE => "SIGFPE (arithmetic fault)",
            libc::SIGTRAP => "SIGTRAP (breakpoint / debugtrap)",
            _ => "signal",
        }
    }

    /// The faulting instruction's address, where we know how to read it.
    unsafe fn fault_pc(uc: *mut libc::c_void) -> usize {
        if uc.is_null() {
            return 0;
        }
        #[cfg(all(target_vendor = "apple", target_arch = "aarch64"))]
        unsafe {
            let uc = uc as *mut libc::ucontext_t;
            let mc = (*uc).uc_mcontext;
            if mc.is_null() { 0 } else { (*mc).__ss.__pc as usize }
        }
        #[cfg(all(target_vendor = "apple", target_arch = "x86_64"))]
        unsafe {
            let uc = uc as *mut libc::ucontext_t;
            let mc = (*uc).uc_mcontext;
            if mc.is_null() { 0 } else { (*mc).__ss.__rip as usize }
        }
        #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
        unsafe {
            (*(uc as *mut libc::ucontext_t)).uc_mcontext.pc as usize
        }
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        unsafe {
            (*(uc as *mut libc::ucontext_t)).uc_mcontext.gregs[libc::REG_RIP as usize] as usize
        }
        #[cfg(not(any(
            all(target_vendor = "apple", any(target_arch = "aarch64", target_arch = "x86_64")),
            all(target_os = "linux", any(target_arch = "aarch64", target_arch = "x86_64"))
        )))]
        {
            0
        }
    }

    extern "C" fn handler(sig: libc::c_int, info: *mut libc::siginfo_t, uc: *mut libc::c_void) {
        use core::fmt::Write as _;
        // One report per process: a fault inside the dump must not recurse,
        // and (N41) one on another thread waits, lest it end the process while
        // the first is still being written. It waits for that thread to end
        // the process; not for ever, should the action before ours go on.
        // SAFETY: the calling thread's own id; a wait a signal handler may make.
        let me = unsafe { libc::pthread_self() } as usize;
        let mut waits = 0;
        let first = loop {
            match REPORTING.compare_exchange(0, me, Ordering::SeqCst, Ordering::SeqCst) {
                Ok(_) => break true,
                Err(who) if who == me || waits == 300 => break false,
                Err(_) => unsafe {
                    waits += 1;
                    libc::poll(core::ptr::null_mut(), 0, 10);
                },
            }
        };
        if first {
            let mut ctx = StackBuf::<768>::new();
            // SAFETY: the kernel hands a valid siginfo/ucontext to an
            // SA_SIGINFO handler.
            let (addr, pc) = unsafe {
                let a = if info.is_null() { 0 } else { (*info).si_addr() as usize };
                (a, fault_pc(uc))
            };
            end_with_fault_message(match sig {
                libc::SIGSEGV | libc::SIGBUS => why_fault(addr),
                libc::SIGFPE => "a division by zero",
                _ => signal_name(sig),
            });
            let _ = write!(ctx, "{} (signal {sig}) at pc {pc:#x}, address {addr:#018x}", signal_name(sig));
            if sig == libc::SIGSEGV || sig == libc::SIGBUS {
                write_fault_target(&mut ctx, addr);
            }
            write_crash_dump(ctx.as_str());
        }
        // Hand the signal back: restore the previous action (or the default)
        // and return, so the faulting instruction re-runs under it.
        if let Some(i) = SIGNALS.iter().position(|&s| s == sig) {
            // SAFETY: PREV[i] was initialised by install before this handler
            // could be invoked for `sig`.
            unsafe {
                let prev = &raw const PREV[i];
                let prev = (*prev).assume_init_ref();
                if prev.sa_sigaction == handler as *const () as usize {
                    libc::signal(sig, libc::SIG_DFL);
                } else {
                    libc::sigaction(sig, prev, core::ptr::null_mut());
                }
            }
        }
    }
}

// ── Windows SEH ───────────────────────────────────────────────────── //

#[cfg(windows)]
#[repr(C)]
struct ExceptionRecord {
    exception_code: u32,
    exception_flags: u32,
    exception_record_chain: *mut ExceptionRecord,
    exception_address: *mut core::ffi::c_void,
    number_parameters: u32,
    /// For an access violation, `[1]` is the faulting data address.
    exception_information: [usize; 15],
}

#[cfg(windows)]
#[repr(C)]
struct ExceptionPointers {
    exception_record: *mut ExceptionRecord,
    context_record: *mut core::ffi::c_void,
}

#[cfg(windows)]
fn install_seh_filter() {
    unsafe extern "system" {
        fn SetUnhandledExceptionFilter(handler: *const core::ffi::c_void)
        -> *mut core::ffi::c_void;
    }
    unsafe {
        SetUnhandledExceptionFilter(
            unhandled_exception_filter as unsafe extern "system" fn(*mut ExceptionPointers) -> i32
                as *const core::ffi::c_void,
        );
    }
}

#[cfg(windows)]
unsafe extern "system" fn unhandled_exception_filter(info: *mut ExceptionPointers) -> i32 {
    use core::fmt::Write as _;
    let mut ctx = StackBuf::<768>::new();
    if !info.is_null() {
        let rec = unsafe { (*info).exception_record };
        if !rec.is_null() {
            let code = unsafe { (*rec).exception_code };
            let addr = unsafe { (*rec).exception_address };
            let _ = write!(
                ctx,
                "{} (code {code:#010x}) at {addr:p}",
                exception_code_name(code)
            );
            // Access violation: name a use-after-free's allocation site.
            if code == 0xC000_0005 && unsafe { (*rec).number_parameters } >= 2 {
                let data = unsafe { (*rec).exception_information[1] };
                end_with_fault_message(why_fault(data));
                write_fault_target(&mut ctx, data);
            }
            end_with_fault_message(exception_code_name(code));
        }
    }
    write_crash_dump(ctx.as_str());
    write_backtrace_to_stderr();
    // EXCEPTION_CONTINUE_SEARCH: let WER / a JIT debugger still fire.
    0
}

/// Make stack overflows reportable rather than silent: reserve guaranteed
/// post-guard-page stack so a handler can run, then catch first-chance.
#[cfg(windows)]
fn install_stack_overflow_handler() {
    ensure_stack_overflow_reserve_this_thread();
    unsafe extern "system" {
        fn AddVectoredExceptionHandler(
            first: u32,
            handler: *const core::ffi::c_void,
        ) -> *mut core::ffi::c_void;
    }
    unsafe {
        AddVectoredExceptionHandler(
            1, // run first
            vectored_stack_overflow_handler
                as unsafe extern "system" fn(*mut ExceptionPointers) -> i32
                as *const core::ffi::c_void,
        );
    }
}

/// Reserve enough stack on the current thread for a handler to run after a
/// stack-overflow guard-page fault. Idempotent; call from every thread that
/// runs NewBF/JIT'd code.
#[cfg(windows)]
pub fn ensure_stack_overflow_reserve_this_thread() {
    unsafe extern "system" {
        fn SetThreadStackGuarantee(stack_size_in_bytes: *mut u32) -> i32;
    }
    let mut guarantee: u32 = 64 * 1024;
    unsafe {
        SetThreadStackGuarantee(&mut guarantee);
    }
}

#[cfg(windows)]
unsafe extern "system" fn vectored_stack_overflow_handler(info: *mut ExceptionPointers) -> i32 {
    const EXCEPTION_CONTINUE_SEARCH: i32 = 0;
    const STATUS_STACK_OVERFLOW: u32 = 0xC000_00FD;
    if !info.is_null() {
        let rec = unsafe { (*info).exception_record };
        if !rec.is_null() && unsafe { (*rec).exception_code } == STATUS_STACK_OVERFLOW {
            let addr = unsafe { (*rec).exception_address };
            let mut ctx = StackBuf::<256>::new();
            use core::fmt::Write as _;
            let _ = write!(
                ctx,
                "EXCEPTION_STACK_OVERFLOW (code 0xc00000fd) at {addr:p}"
            );
            write_crash_dump(ctx.as_str());
        }
    }
    // Never swallow — let normal dispatch proceed.
    EXCEPTION_CONTINUE_SEARCH
}

#[cfg(windows)]
fn exception_code_name(code: u32) -> &'static str {
    match code {
        0xC000_0005 => "EXCEPTION_ACCESS_VIOLATION",
        0xC000_0006 => "EXCEPTION_IN_PAGE_ERROR",
        0x8000_0003 => "EXCEPTION_BREAKPOINT", // debugtrap / int3
        0x8000_0004 => "EXCEPTION_SINGLE_STEP",
        0xC000_001D => "EXCEPTION_ILLEGAL_INSTRUCTION", // trap / ud2
        0xC000_0025 => "EXCEPTION_NONCONTINUABLE_EXCEPTION",
        0xC000_008C => "EXCEPTION_ARRAY_BOUNDS_EXCEEDED",
        0xC000_008E => "EXCEPTION_FLT_DIVIDE_BY_ZERO",
        0xC000_0090 => "EXCEPTION_FLT_INVALID_OPERATION",
        0xC000_0091 => "EXCEPTION_FLT_OVERFLOW",
        0xC000_0094 => "EXCEPTION_INT_DIVIDE_BY_ZERO",
        0xC000_0095 => "EXCEPTION_INT_OVERFLOW",
        0xC000_0096 => "EXCEPTION_PRIV_INSTRUCTION",
        0xC000_00FD => "EXCEPTION_STACK_OVERFLOW",
        _ => "EXCEPTION_UNKNOWN",
    }
}

// ──────────────────────────────────────────────────────────────────── //
// Symbolicated backtrace (Windows, DbgHelp)                            //
// ──────────────────────────────────────────────────────────────────── //
//
// Frames-with-names turn "died at 0x7ff6…" into "died in foo::bar+0x2c" — the
// difference between an afternoon and a glance. `RtlCaptureStackBackTrace`
// grabs the current stack's return addresses (one call — far simpler than the
// full `StackWalk64`/`STACKFRAME64` dance) and DbgHelp `SymFromAddr` names
// them. DbgHelp is NOT signal-safe (it allocates, locks, and loads PDBs), so
// this runs only from the panic hook and the *last-chance* SEH filter — where
// the process is already terminating — never the first-chance stack-overflow
// VEH, which has almost no stack. Best-effort: any failure just drops a name.

#[cfg(windows)]
mod bt {
    use super::StackBuf;
    use core::ffi::{CStr, c_char, c_void};
    use std::sync::Once;

    const MAX_NAME: usize = 1024;
    const SYMOPT_UNDNAME: u32 = 0x0000_0002;
    const SYMOPT_LOAD_LINES: u32 = 0x0000_0010;

    /// Mirrors `dbghelp.h`'s `SYMBOL_INFO`. `#[repr(C)]` reproduces its
    /// padding; the `Name` flexible array is over-allocated via [`SymBuf`].
    #[repr(C)]
    struct SymbolInfo {
        size_of_struct: u32,
        type_index: u32,
        reserved: [u64; 2],
        index: u32,
        size: u32,
        mod_base: u64,
        flags: u32,
        value: u64,
        address: u64,
        register: u32,
        scope: u32,
        tag: u32,
        name_len: u32,
        max_name_len: u32,
        name: [c_char; 1],
    }

    /// `SYMBOL_INFO` + a trailing name buffer, stack-allocated (no heap in the
    /// handler). `name` abuts `name_tail`, giving `MAX_NAME` bytes for the name.
    #[repr(C)]
    struct SymBuf {
        info: SymbolInfo,
        name_tail: [c_char; MAX_NAME],
    }

    unsafe extern "system" {
        fn RtlCaptureStackBackTrace(
            frames_to_skip: u32,
            frames_to_capture: u32,
            back_trace: *mut *mut c_void,
            back_trace_hash: *mut u32,
        ) -> u16;
        fn GetCurrentProcess() -> *mut c_void;
        fn GetModuleHandleW(name: *const u16) -> *mut c_void;
        fn GetModuleFileNameA(module: *mut c_void, filename: *mut u8, size: u32) -> u32;
    }

    #[link(name = "dbghelp")]
    unsafe extern "system" {
        fn SymInitialize(process: *mut c_void, search_path: *const c_char, invade: i32) -> i32;
        fn SymRefreshModuleList(process: *mut c_void) -> i32;
        fn SymSetOptions(options: u32) -> u32;
        fn SymLoadModuleEx(
            process: *mut c_void,
            file: *mut c_void,
            image_name: *const c_char,
            module_name: *const c_char,
            base: u64,
            size: u32,
            data: *const c_void,
            flags: u32,
        ) -> u64;
        fn SymFromAddr(
            process: *mut c_void,
            address: u64,
            displacement: *mut u64,
            symbol: *mut SymbolInfo,
        ) -> i32;
    }

    fn ensure_sym_init() -> *mut c_void {
        static ONCE: Once = Once::new();
        let process = unsafe { GetCurrentProcess() };
        ONCE.call_once(|| unsafe {
            // Not deferred: load module symbols at init (`invade = TRUE`) so
            // our own PDB resolves. Without a symbol-server `_NT_SYMBOL_PATH`
            // this only touches local PDBs, so it stays fast.
            SymSetOptions(SYMOPT_UNDNAME | SYMOPT_LOAD_LINES);
            SymInitialize(process, core::ptr::null(), 1);
            SymRefreshModuleList(process);
            // `invade`/refresh register the system DLLs but routinely skip the
            // main exe, leaving our own frames unresolved (SymFromAddr → 487
            // ERROR_INVALID_ADDRESS). Register it explicitly: its base is the
            // exe HMODULE; SymLoadModuleEx reads the PDB path from the image.
            let base = GetModuleHandleW(core::ptr::null());
            let mut path = [0u8; 260];
            let n = GetModuleFileNameA(base, path.as_mut_ptr(), path.len() as u32);
            if !base.is_null() && n > 0 {
                SymLoadModuleEx(
                    process,
                    core::ptr::null_mut(),
                    path.as_ptr() as *const c_char,
                    core::ptr::null(),
                    base as usize as u64,
                    0,
                    core::ptr::null(),
                    0,
                );
            }
        });
        process
    }

    /// Append a symbolicated backtrace of the current stack to `buf`. `skip`
    /// drops that many innermost frames in addition to this function's own.
    ///
    /// Frame naming is best-effort: DLL-export frames (system functions) name
    /// reliably; naming our *own* frames additionally needs DbgHelp to load
    /// the image's PDB, which the in-box `dbghelp.dll` doesn't always manage
    /// (returns `ERROR_INVALID_ADDRESS`) — richer coverage wants a newer SDK
    /// `dbghelp.dll` shipped alongside, a follow-on. Unresolved frames print
    /// the raw address, still mappable via the linker `.map` / a debugger.
    pub(super) fn append_backtrace<const N: usize>(buf: &mut StackBuf<N>, skip: u32) {
        use core::fmt::Write as _;
        let process = ensure_sym_init();

        let mut frames: [*mut c_void; 62] = [core::ptr::null_mut(); 62];
        let n = unsafe {
            RtlCaptureStackBackTrace(skip + 1, 62, frames.as_mut_ptr(), core::ptr::null_mut())
        } as usize;
        if n == 0 {
            return;
        }
        let _ = write!(
            buf,
            "------------------------------------------------------------\n\
             BACKTRACE  ({n} frames)\n"
        );
        for (i, &addr) in frames.iter().take(n).enumerate() {
            let pc = addr as usize as u64;
            let mut sb: SymBuf = unsafe { core::mem::zeroed() };
            sb.info.size_of_struct = core::mem::size_of::<SymbolInfo>() as u32;
            sb.info.max_name_len = MAX_NAME as u32;
            let mut disp: u64 = 0;
            let ok = unsafe { SymFromAddr(process, pc, &mut disp, &mut sb.info) };
            if ok != 0 {
                let name = unsafe { CStr::from_ptr(sb.info.name.as_ptr()) }
                    .to_str()
                    .unwrap_or("<non-utf8>");
                let _ = writeln!(buf, "  #{i:<2} {name}+{disp:#x}  [{pc:#018x}]");
            } else {
                let _ = writeln!(buf, "  #{i:<2} [{pc:#018x}]  <no symbol>");
            }
        }
    }
}

/// Append a symbolicated backtrace of the current stack to stderr (its own
/// flush so the main dump survives even if symbolication wedges).
#[cfg(windows)]
fn write_backtrace_to_stderr() {
    let mut buf = StackBuf::<8192>::new();
    bt::append_backtrace(&mut buf, 1); // skip this helper's frame
    write_bytes_to_stderr(buf.as_bytes());
}

#[cfg(test)]
mod tests {
    #[test]
    fn quarantine_ring_finds_the_freed_range_and_its_site() {
        // Fake, never-dereferenced addresses far from any real mapping.
        // Its own ring: the guard tests running in parallel publish into and
        // clear the global one (that made this test flaky).
        let ring = QRing::new();
        let base = 0x7e00_0000_0000usize;
        ring.note(base, 0x4000, Some(3));
        assert_eq!(ring.containing(base + 0x18), Some((base, Some(3))));
        assert_eq!(ring.containing(base + 0x3fff), Some((base, Some(3))));
        assert_eq!(ring.containing(base + 0x4000), None);
        let mut b = StackBuf::<256>::new();
        write_fault_target_in(&ring, &mut b, base + 8);
        assert!(b.as_str().contains("use-after-free"), "{}", b.as_str());
        assert!(b.as_str().contains("allocated at"), "{}", b.as_str());
    }

    use super::*;
    use core::fmt::Write as _;

    #[test]
    fn stackbuf_truncates_and_roundtrips() {
        let mut b = StackBuf::<8>::new();
        let _ = write!(b, "abcdefghIJKL"); // 12 bytes into 8
        assert_eq!(b.as_str(), "abcdefgh");
    }

    /// The backtrace resolves frames to names. The debug test binary has a
    /// PDB, so SymFromAddr names this crate's frames; their (mangled) symbols
    /// embed the identifiers, so the test fn / crate name appears.
    // Truly Windows-only: DbgHelp symbolication.
    #[cfg(windows)]
    #[test]
    fn backtrace_resolves_named_frames() {
        let mut b = StackBuf::<8192>::new();
        super::bt::append_backtrace(&mut b, 0);
        let s = b.as_str();
        assert!(s.contains("BACKTRACE"), "no backtrace header:\n{s}");
        // The thread-root frames (ntdll / kernel32 exports) reliably
        // symbolicate, proving the capture → SymFromAddr → name path works end
        // to end. (Naming our own Rust frames also needs DbgHelp to load the
        // exe's PDB — see append_backtrace's note.)
        assert!(
            s.contains("RtlUserThreadStart") || s.contains("BaseThreadInitThunk"),
            "no frame resolved to a name:\n{s}"
        );
    }

    #[test]
    fn dump_reports_no_guard() {
        let mut b = StackBuf::<4096>::new();
        format_dump(
            &mut b,
            "EXCEPTION_ILLEGAL_INSTRUCTION (code 0xc000001d) at 0x140001234",
            None,
        );
        let s = b.as_str();
        assert!(s.contains("NEWBF CRASH DUMP"), "{s}");
        assert!(s.contains("EXCEPTION_ILLEGAL_INSTRUCTION"), "{s}");
        assert!(s.contains("MEMORY GUARD"), "{s}");
        assert!(s.contains("(memory guard not installed)"), "{s}");
    }

    #[test]
    fn dump_reports_guard_metrics() {
        let g = GuardSnapshot {
            live_allocs: 3,
            live_bytes: 4096,
            total_allocs: 10,
            total_frees: 7,
            last_free: 0xDEAD_BEEF,
        };
        let mut b = StackBuf::<4096>::new();
        format_dump(&mut b, "", Some(g));
        let s = b.as_str();
        assert!(s.contains("live allocations     : 3"), "{s}");
        assert!(s.contains("total frees          : 7"), "{s}");
        assert!(s.contains("deadbeef"), "{s}");
    }

    #[test]
    fn guard_shadow_publishes() {
        // The public publish API feeds guard_snapshot(); exercise it without
        // depending on cross-test ordering of the install flag.
        note_memory_guard_installed();
        update_guard_metrics(1, 64, 2, 1);
        note_free(0x1000);
        let snap = guard_snapshot().expect("installed");
        assert_eq!(snap.live_allocs, 1);
        assert_eq!(snap.total_allocs, 2);
    }

    // Truly Windows-only: SEH exception codes.
    #[cfg(windows)]
    #[test]
    fn exception_names_known() {
        assert_eq!(
            exception_code_name(0xC000_0005),
            "EXCEPTION_ACCESS_VIOLATION"
        );
        assert_eq!(
            exception_code_name(0xC000_001D),
            "EXCEPTION_ILLEGAL_INSTRUCTION"
        );
        assert_eq!(exception_code_name(0x8000_0003), "EXCEPTION_BREAKPOINT");
        assert_eq!(exception_code_name(0x1234), "EXCEPTION_UNKNOWN");
    }
}
