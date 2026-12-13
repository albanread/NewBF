//! `newbf-llvm` — the NewBF backend: LLVM lowering, JIT, and AOT.
//!
//! Lowers `newbf-ir` to LLVM IR and then to machine code along two
//! paths that share everything up to the final step:
//!
//!   - **JIT** — for the REPL, hot code swapping, and fast iteration.
//!   - **AOT** — emit an object file and link a standalone native
//!     executable (a first-class v1 target, not deferred).
//!
//! Per-method opt levels (mixed optimization) are realized through
//! per-function LLVM pass pipelines. Emits LLVM IR, mixed-opt, and asm
//! reports.
//!
//! Sprint 07: IR→LLVM lowering + the `dump-llvm` report (this file's
//! [`emit_module`]). The JIT memory manager + Win64 SEH registration are
//! lifted from NewM2's `newm2-llvm` when the ORC JIT spike lands.

mod aot;
mod jit;
mod jit_mm;
mod lower;
mod mapsym;
mod sig_lint;
mod undef_lint;

pub use aot::{build_runtime_for_tests, emit_object, emit_object_to_memory, exe_extension, link_executable, obj_extension};
pub use jit::{OrcJit, ir_reachable, jit_defined_functions};
pub use lower::{emit_module, lower_to_string, verify_module};
pub use mapsym::symbolicate;
pub use sig_lint::{check_call_signatures, check_module, mismatched_indirect_calls};
pub use undef_lint::{check_undefs, undef_operands};

// Guard lifecycle re-export (memory-safety.md §A5/§A4, MS-T3). The guard's
// MODE/ledger atomics live in the `newbf-runtime` instance linked into the
// HOST process (driver, run-corpus harness, comptime). Those hosts already
// depend on `newbf-llvm`; re-exporting the lifecycle here lets them flip the
// guard mode, reset the ledger between programs, and read the live-count
// WITHOUT taking a new direct Cargo dep on `newbf-runtime` (the JIT'd Beef
// code's `newbf_alloc`/`newbf_free` resolve via the MS-T0 absolute-symbol
// seam, so the host only needs the *lifecycle* — set the mode, reset, report).
pub use newbf_runtime::{
    AllocSiteRaw, GuardMode, LeakReport, format_site, install_crash_handler, live_count,
    register_alloc_sites, report_leaks, reset as guard_reset, set_fault_message, set_guard_mode,
};

/// MS-T7: register a JIT'd module's `__newbf_alloc_sites` table with the runtime
/// guard so a UAF / double-free / leak report names `<function> @ file:line`
/// (memory-safety.md §A7). Looks up the emitted table global by name in `jit`
/// and registers its address + `ir.alloc_sites.len()` entries. A no-op (clears
/// the table) when the table global is absent — release builds omit it, and an
/// allocation-free debug program still emits an empty table that resolves to a
/// clean `None`. The host MUST keep `jit` alive for as long as any report may
/// run (the table strings live in the JIT'd module's constant memory).
///
/// This is the JIT side of the registration seam; the AOT side calls the C-ABI
/// `newbf_register_alloc_sites` from the entry stub (MS-T3b).
pub fn register_alloc_sites_from_jit(jit: &OrcJit, ir: &newbf_ir::Module) {
    match jit.lookup("__newbf_alloc_sites") {
        Some(addr) => {
            // SAFETY: `addr` is the emitted `[N x %struct.AllocSite]` global with
            // exactly `ir.alloc_sites.len()` entries (the backend emits both from
            // the same `ir.alloc_sites`); its `char8*` strings are private
            // constants living for the JIT's lifetime, which the caller keeps
            // mapped per this function's contract.
            unsafe {
                register_alloc_sites(addr as *const AllocSiteRaw, ir.alloc_sites.len());
            }
        }
        // No table (release / no emission): clear any stale registration so a
        // resolve falls back to the bare address.
        None => unsafe { register_alloc_sites(core::ptr::null(), 0) },
    }
}
