//! `newbf-comptime` — the NewBF compile-time execution engine.
//!
//! **Comptime runs on the JIT, not an interpreter** — a deliberate reversal
//! of Beef, whose `CeMachine` is a bytecode VM. A `[Comptime]`/`const` method
//! lowers through the *same* `newbf-ir → newbf-llvm → ORC` pipeline as
//! application code (the IR is environment-agnostic by design) and is *called
//! during compilation*; its result folds back into the def graph. Invoked
//! re-entrantly from `newbf-sema` via a callback, so sema needn't depend on
//! the backend.
//!
//! Because it runs *native user code inside the compiler*, comptime needs the
//! crash machinery more than the application does: a comptime fault must
//! become a diagnostic, not a dead compiler. Safety = the Win64 SEH boundary
//! (`newbf-runtime::crash_dump`) + bounded execution (step/time/mem) around
//! each call — those arrive with the breadth work.
//!
//! **Sprint 08 = this tracer bullet:** JIT-evaluate a nullary `const`
//! function and read its value back, proving the loop end-to-end on the real
//! `OrcJit`. Breadth — the reflection/emit FFI table, the fixpoint worklist
//! (comptime can emit types that need resolving and trigger more comptime),
//! arg/result marshalling (incl. source-emit-and-reparse for generated type
//! bodies), and JITDylib + `ResourceTracker` world management — lands in
//! Sprints 19–21. Reference: `E:\beef\IDEHelper\Compiler\CeMachine.cpp`.

mod check;
mod emit;
mod eval;
mod fold;

pub use check::{Mistake, check, check_as, ended};
pub use emit::{
    run_emission, run_emission_with, EmitConfig, EmitOutcome, DEFAULT_MAX_EMIT_BYTES,
    DEFAULT_MAX_EMIT_ROUNDS, __newbf_ct_emit,
};
pub use eval::{eval_const, eval_const_i64, EvalError};
pub use fold::fold_comptime;

// Re-export the IR-side emit-job record so emission consumers (the driver,
// CB-T3's sema integration) can name it via `newbf_comptime::EmitJob` too.
pub use newbf_ir::EmitJob;

/// N46: `Compiler.IsComptime` (CompilerMore.bf) of a module that is run while
/// the program is compiled.
pub(crate) fn at_compile(m: &mut newbf_ir::Module) {
    if let Some(g) = m.globals.iter_mut().find(|g| g.name == "Compiler.sAtCompile") {
        g.init = Some(newbf_ir::Const::Bool(true));
    }
}
