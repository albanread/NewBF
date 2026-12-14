//! A program of the corpora, compiled and run in this process.

use newbf_lexer::FileId;
use newbf_llvm::OrcJit;
use newbf_parser::parse_file;
use newbf_sema::SourceFile;

/// The `// expect: N` value from the program's header.
pub fn expected(src: &str) -> Option<i32> {
    src.lines().find_map(|l| {
        l.trim()
            .strip_prefix("// expect:")
            .and_then(|n| n.trim().parse().ok())
    })
}

/// Parse → analyze → lower → JIT → call `Program.Main`, returning its `i32`.
/// `name` is the source file's name, threaded into the MS-T7 alloc-site table
/// (metadata only — it does not affect the returned value).
pub fn run_named(src: &str, name: &str) -> i32 {
    let (unit, pdiags) = parse_file(src, FileId(0));
    assert!(pdiags.is_empty(), "parse diagnostics: {pdiags:?}");
    let files = [SourceFile {
        file: FileId(0),
        src,
        unit: &unit,
        name,
    }];
    // Drive comptime member emission to a fixpoint (CB-T4). `run_emission`
    // analyzes + lowers internally each round, splicing emitted `extension`s and
    // re-lowering until no new member is emitted, then strips the emitter/shim so
    // the final module JIT-links clean. For the generator-free programs (the
    // entire current corpus) this is the no-op fast path: it lowers once and
    // returns verbatim, so behavior is unchanged.
    let (mut module, emit) =
        newbf_comptime::run_emission(&files).expect("comptime emission succeeds");
    // Positive corpus programs must converge cleanly: any emission diagnostic (a
    // tripped round/byte cap or a generated-code analyze diagnostic) is a failure
    // here (CB-T5 — the harness surfaces emission diagnostics like the driver).
    assert!(
        emit.diagnostics.is_empty(),
        "comptime emission produced diagnostics: {:?}",
        emit.diagnostics
    );
    // Fold comptime call sites into width-correct constants (CB-T6) and drop the
    // compile-time-only functions. The driver runs `fold_comptime` after
    // `run_emission` on the final module; the run-corpus harness mirrors that so a
    // `[Comptime]` call (e.g. `comptime_eval_i32_arg.bf`'s `F(7)`) collapses to a
    // literal and the comptime function is gone — otherwise it would survive as a
    // real call (verify-noise) or, for a value-folded program, never reach the
    // value the `// expect:` header asserts. A no-op when `module.comptime` is
    // empty (every emission-only and ordinary program), so behavior is unchanged.
    newbf_comptime::fold_comptime(&mut module).expect("comptime fold succeeds");
    // N27: rooted at the entry, as `newbf-driver run` does.
    let jit = OrcJit::from_ir_entry(&module, &["Program.Main"]).expect("jit builds");
    let addr = jit.lookup("Program.Main").expect("Program.Main resolves");
    // SAFETY: corpus entries are `static int32 Main()` — a nullary `i32` fn.
    let main: extern "C" fn() -> i32 = unsafe { std::mem::transmute(addr) };
    main()
}
