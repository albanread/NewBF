//! Compile-and-run corpus: every `.bf` in `beef-tests/run-corpus/` is a
//! self-contained `Program.Main` returning `int32`, with a `// expect: N`
//! header. This harness drives the *whole* pipeline — parse → analyze → lower
//! → LLVM → JIT — then calls `Program.Main` and checks its value. Behavioral,
//! not golden-IR: it catches "the meaning changed", which is what found the
//! `int32 x = 0` stack-overrun bug (a store wider than the slot) that the LLVM
//! verifier happily accepted.
//!
//! JIT (not AOT) so there's no per-program link; the AOT path has its own
//! end-to-end coverage in `newbf-llvm`.

use std::path::PathBuf;

use newbf_lexer::FileId;
use newbf_llvm::{GuardMode, OrcJit};
use newbf_parser::parse_file;
use newbf_sema::SourceFile;

fn corpus_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../beef-tests/run-corpus")
}

/// The `// expect: N` value from the program's header.
fn expected(src: &str) -> Option<i32> {
    src.lines().find_map(|l| {
        l.trim()
            .strip_prefix("// expect:")
            .and_then(|n| n.trim().parse().ok())
    })
}

/// Parse → analyze → lower → JIT → call `Program.Main`, returning its `i32`.
/// `name` is the source file's name, threaded into the MS-T7 alloc-site table
/// (metadata only — it does not affect the returned value).
fn run_named(src: &str, name: &str) -> i32 {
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

#[test]
fn run_corpus_programs_produce_expected_values() {
    // The compiler runs on a program's main thread, which has 8 MB where a
    // test's has 2: `n44_deep.bf` nests forty calls.
    std::thread::Builder::new().stack_size(8 << 20).spawn(whole_corpus).unwrap().join().unwrap();
}

fn whole_corpus() {
    // MS-T3: run the whole value corpus under the **Stomp** memory guard. The
    // guard's MODE/ledger atomics live in THIS host's `newbf-runtime`; JIT'd
    // Beef code's `newbf_alloc`/`newbf_free` (resolved via the MS-T0 absolute-
    // symbol seam) then route through the quarantining stomp allocator + ledger
    // — so this value harness also exercises the real guard end-to-end (arrays,
    // closures, objects), not just Thunk passthrough.
    //
    // Crash handler armed so any guard-exposed UAF/double-free produces a dump
    // (it would also kill the harness — observable faults are the guard_corpus
    // child-process harness's job; here Stomp must simply stay value-correct).
    newbf_llvm::install_crash_handler();
    newbf_llvm::set_guard_mode(GuardMode::Stomp);
    newbf_sema::set_bounds_checks(true);

    let dir = corpus_dir();
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("read {}: {e}", dir.display()))
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|x| x.to_str()) == Some("bf"))
        .collect();
    // Dev convenience: `NEWBF_CORPUS_FILTER=generic_iface` runs only the
    // programs whose file name contains the substring. Unset → the full corpus.
    if let Ok(f) = std::env::var("NEWBF_CORPUS_FILTER") {
        paths.retain(|p| p.file_name().is_some_and(|n| n.to_string_lossy().contains(&f)));
    }
    paths.sort();
    assert!(!paths.is_empty(), "no .bf programs in {}", dir.display());

    for path in &paths {
        let src = std::fs::read_to_string(path).unwrap();
        let name = path.file_name().unwrap().to_string_lossy();
        let exp = expected(&src).unwrap_or_else(|| panic!("{name}: missing `// expect: N`"));
        let got = run_named(&src, &name);
        assert_eq!(
            got, exp,
            "{name}: Program.Main returned {got}, expected {exp}"
        );
        eprintln!("  {name:<16} → {got}  ✓");
        // Clear the ledger + release quarantined VM ranges between programs so a
        // pointer freed in program N can't false-positive in N+1 and address-
        // space growth stays bounded (memory-safety.md §4, R4). We deliberately
        // do NOT call `report_leaks` — this is a value-checking harness, not a
        // leak gate, and the corpus contains genuine never-deleted leaks
        // (prelude_probe, list_hof, …) that MS-T5.5 reconciles; a leak here must
        // NOT fail the harness (R4 "atexit leak report suppressed under the
        // value harness").
        newbf_llvm::guard_reset();
    }
    eprintln!(
        "run-corpus: {} programs compiled + ran with correct results (Stomp guard)",
        paths.len()
    );
}

/// N4: a bare name that is neither a local/param, a field/property of `this`
/// (or a base), nor a static of the type, its bases or its enclosing types is a
/// compile-time diagnostic naming it — never a silent `undef`. A field of the
/// SAME name in an unrelated class does not make it resolve.
#[test]
fn unresolved_bare_name_is_a_diagnostic() {
    let src = "class Other { int32 mMissing; }\n\
               class C {\n\
               \tint32 mVal;\n\
               \tpublic int32 Get() { return mVal + mMissing; }\n\
               }\n\
               class Program { public static int32 Main() { return 0; } }\n";
    let (unit, pdiags) = parse_file(src, FileId(0));
    assert!(pdiags.is_empty(), "parse diagnostics: {pdiags:?}");
    let files = [SourceFile {
        file: FileId(0),
        src,
        unit: &unit,
        name: "unresolved.bf",
    }];
    let (_module, emit) = newbf_comptime::run_emission(&files).expect("emission returns Ok");
    assert_eq!(emit.diagnostics.len(), 1, "{:?}", emit.diagnostics);
    let d = &emit.diagnostics[0];
    assert!(
        d.contains("`mMissing`") && d.contains("unresolved.bf:4") && d.contains("C.Get"),
        "{d}"
    );
}

/// N12: a call to a bare name that resolves to nothing is a diagnostic with
/// file and line on every platform, never a call to an outside symbol of that
/// name (ROSLIN's static JIT would fail only at run time). A declared
/// `[LinkName]` extern still names its C symbol.
#[test]
fn unknown_bare_call_is_a_diagnostic() {
    let src = "class Program {\n\
               \t[LinkName(\"abs\")] static extern int32 CAbs(int32 v);\n\
               \tpublic static int32 Main() {\n\
               \t\tint32 a = CAbs(-2);\n\
               \t\treturn a + strlen(\"x\") + (int32)GetTickCount();\n\
               \t}\n\
               }\n";
    let (unit, pdiags) = parse_file(src, FileId(0));
    assert!(pdiags.is_empty(), "parse diagnostics: {pdiags:?}");
    let files = [SourceFile {
        file: FileId(0),
        src,
        unit: &unit,
        name: "unknown_call.bf",
    }];
    let (_module, emit) = newbf_comptime::run_emission(&files).expect("emission returns Ok");
    assert_eq!(emit.diagnostics.len(), 2, "{:?}", emit.diagnostics);
    for (d, n) in emit.diagnostics.iter().zip(["strlen", "GetTickCount"]) {
        assert!(
            d.contains(&format!("`{n}`")) && d.contains("unknown_call.bf:5") && d.contains("Program.Main"),
            "{d}"
        );
    }
}

/// N8: a bare `.Case` with no known target enum, whose name is a case of more
/// than one enum, is a diagnostic with file and line — never a silent `undef`.
#[test]
fn ambiguous_bare_enum_case_is_a_diagnostic() {
    let src = "enum A { case X; case Y; }\n\
               enum B { case X; case Z; }\n\
               class Program {\n\
               \tstatic void Take(int32 v) {}\n\
               \tpublic static int32 Main() { Take((int32)(.X)); return 0; }\n\
               }\n";
    let (unit, pdiags) = parse_file(src, FileId(0));
    assert!(pdiags.is_empty(), "parse diagnostics: {pdiags:?}");
    let files = [SourceFile {
        file: FileId(0),
        src,
        unit: &unit,
        name: "ambig.bf",
    }];
    let (_module, emit) = newbf_comptime::run_emission(&files).expect("emission returns Ok");
    assert!(
        emit.diagnostics.iter().any(|d| d.contains("ambig.bf:5") && d.contains("`.X` is ambiguous") && d.contains("A, B")),
        "{:?}",
        emit.diagnostics
    );
}

/// N8: a CLASS called by its type name (`C(1)`) is a diagnostic with file and
/// line (it needs `new` / `scope`) — it used to lower to a call of an
/// undefined symbol `C` and fail only at link time.
#[test]
fn class_called_like_a_function_is_a_diagnostic() {
    let src = "class C { public this(int32 v) {} }\n\
               class Program {\n\
               \tpublic static int32 Main() {\n\
               \t\tlet c = C(1);\n\
               \t\treturn 0;\n\
               \t}\n\
               }\n";
    let (unit, pdiags) = parse_file(src, FileId(0));
    assert!(pdiags.is_empty(), "parse diagnostics: {pdiags:?}");
    let files = [SourceFile {
        file: FileId(0),
        src,
        unit: &unit,
        name: "classcall.bf",
    }];
    let (_module, emit) = newbf_comptime::run_emission(&files).expect("emission returns Ok");
    assert!(
        emit.diagnostics.iter().any(|d| d.contains("classcall.bf:4") && d.contains("new C(")),
        "{:?}",
        emit.diagnostics
    );
}

/// N8: a generic method whose type argument no value argument determines
/// (`R Make<R>()` called as `Make()`) is a diagnostic asking for explicit type
/// arguments — never a call to a monomorph that was never emitted.
#[test]
fn uninferable_generic_call_is_a_diagnostic() {
    let src = "class Program {\n\
               \tstatic R Make<R>() { return default; }\n\
               \tpublic static int32 Main() {\n\
               \t\tint32 v = Make();\n\
               \t\treturn v;\n\
               \t}\n\
               }\n";
    let (unit, pdiags) = parse_file(src, FileId(0));
    assert!(pdiags.is_empty(), "parse diagnostics: {pdiags:?}");
    let files = [SourceFile {
        file: FileId(0),
        src,
        unit: &unit,
        name: "noinfer.bf",
    }];
    let (_module, emit) = newbf_comptime::run_emission(&files).expect("emission returns Ok");
    assert!(
        emit.diagnostics.iter().any(|d| d.contains("noinfer.bf:4") && d.contains("cannot infer the type arguments of generic method `Make`")),
        "{:?}",
        emit.diagnostics
    );
}

/// N22: `fallthrough;` in the last arm of a switch (there is no next arm to
/// fall into) is a diagnostic.
#[test]
fn fallthrough_from_last_arm_is_a_diagnostic() {
    let src = "class Program {\n\
               \tpublic static int32 Main() {\n\
               \t\tint r = 0;\n\
               \t\tswitch (r) {\n\
               \t\tcase 0: r = 1;\n\
               \t\tdefault: r = 2; fallthrough;\n\
               \t\t}\n\
               \t\treturn (int32)r;\n\
               \t}\n\
               }\n";
    let (unit, pdiags) = parse_file(src, FileId(0));
    assert!(pdiags.is_empty(), "parse diagnostics: {pdiags:?}");
    let files = [SourceFile {
        file: FileId(0),
        src,
        unit: &unit,
        name: "ft.bf",
    }];
    let (_module, emit) = newbf_comptime::run_emission(&files).expect("emission returns Ok");
    assert!(
        emit.diagnostics.iter().any(|d| d.contains("ft.bf:6") && d.contains("`fallthrough` is only allowed")),
        "{:?}",
        emit.diagnostics
    );
}

/// N10: a member declaration inside an initializer (an anonymous extension,
/// `new T() { public int mB = 5; }`) is a compile diagnostic. The parser used
/// to skip it silently, dropping the member.
#[test]
fn member_declaration_in_initializer_is_a_diagnostic() {
    // N30, N34: an anonymous subtype (see anon_subclass_append.bf and
    // init_members_anon.bf), except with constructor arguments to a generic
    // base, which is not supported.
    let src = "class T<U> { public U mA; public this(U a) { mA = a; } }\nclass Program {\n\tpublic static int32 Main() { let t = new T<int>(3) { public int mB = 5; }; delete t; return 0; }\n}\n";
    let (unit, _) = parse_file(src, FileId(0));
    let files = [SourceFile { file: FileId(0), src, unit: &unit, name: "m.bf" }];
    let (module, emit) = newbf_comptime::run_emission(&files).expect("emission runs");
    let all: Vec<&String> = module.diagnostics.iter().chain(emit.diagnostics.iter()).collect();
    assert!(
        all.iter().any(|d| d.contains("m.bf:3") && d.contains("member declarations in this initializer")),
        "expected an initializer diagnostic, got {all:?}"
    );
}

/// N30: the instances of a generic type emit into one extension of it, so
/// an `[OnCompile]` generator whose text depends on the type arguments is a
/// diagnostic, not one instance's members given to all.
#[test]
fn generic_emission_that_differs_per_instance_is_a_diagnostic() {
    let src = "class Program {\n\tstruct Box<T> {\n\t\t[OnCompile(.TypeInit), Comptime]\n\t\tpublic static void Gen() { Compiler.EmitTypeBody(typeof(Self), scope $\"public int S() => {sizeof(T)};\"); }\n\t}\n\tpublic static int32 Main() { Box<int> b = .(); Box<int8> c = .(); return (int32)(b.S() + c.S()); }\n}\n";
    let (unit, _) = parse_file(src, FileId(0));
    let files = [SourceFile { file: FileId(0), src, unit: &unit, name: "g.bf" }];
    let (module, emit) = newbf_comptime::run_emission(&files).expect("emission runs");
    let all: Vec<&String> = module.diagnostics.iter().chain(emit.diagnostics.iter()).collect();
    assert!(
        all.iter().any(|d| d.contains("emit different members")),
        "expected a per-instance emission diagnostic, got {all:?}"
    );
}

/// N38: a fraction into an integer, and a literal its type has no room for,
/// need a cast (as upstream); they used to be cut short without a word.
#[test]
fn narrowing_without_a_cast_is_a_diagnostic() {
    let src = "class Program {\n\
               \tstatic void Take(uint8 x) { }\n\
               \tpublic static int32 Main() {\n\
               \t\tint i = 2.5;\n\
               \t\tuint8 b = 300;\n\
               \t\tTake(1000);\n\
               \t\tint c = (int)2.5;\n\
               \t\tuint8 d = (uint8)300;\n\
               \t\tuint8 e = 255;\n\
               \t\treturn 0;\n\
               \t}\n\
               }\n";
    let (unit, _) = parse_file(src, FileId(0));
    let files = [SourceFile { file: FileId(0), src, unit: &unit, name: "n.bf" }];
    let (module, emit) = newbf_comptime::run_emission(&files).expect("emission runs");
    let mut all: Vec<String> = module.diagnostics.iter().chain(emit.diagnostics.iter()).cloned().collect();
    all.sort();
    all.dedup();
    assert_eq!(all.len(), 3, "{all:?}");
    for (d, want) in all.iter().zip(["n.bf:4", "n.bf:5", "n.bf:6"]) {
        assert!(d.contains(want), "{d}");
    }
}

/// N19: no silent defaults. A call that resolves to nothing used to lower to
/// an `undef` that the undef lint never saw when the value was discarded (an
/// expression statement): the program compiled and the call never ran. An
/// expression that lowers to `undef` with no diagnostic is now one itself.
#[test]
fn discarded_unresolved_call_is_a_diagnostic() {
    let src = "class Box { public T Get<T>(T x) { return x; } }\n\
               class Program {\n\
               \tstatic Box Make() { return new Box(); }\n\
               \tpublic static int32 Main() {\n\
               \t\tMake().Got<int32>(5);\n\
               \t\treturn 0;\n\
               \t}\n\
               }\n";
    let (unit, pdiags) = parse_file(src, FileId(0));
    assert!(pdiags.is_empty(), "parse diagnostics: {pdiags:?}");
    let files = [SourceFile {
        file: FileId(0),
        src,
        unit: &unit,
        name: "discarded.bf",
    }];
    let (_module, emit) = newbf_comptime::run_emission(&files).expect("emission returns Ok");
    assert_eq!(emit.diagnostics.len(), 1, "{:?}", emit.diagnostics);
    let d = &emit.diagnostics[0];
    assert!(d.contains("discarded.bf:5") && d.contains("`Box` has no method `Got`"), "{d}");
}

/// N23: no silent default allocator. A `new:q` / `delete:q` whose qualifier
/// is not an allocator, an allocator with no method for the allocation, and
/// an allocator with no `Free` are diagnostics (they used to fall back to the
/// default heap without a word).
#[test]
fn unusable_allocator_is_a_diagnostic() {
    let src = "class OnlyAlloc { public void* Alloc(int size, int align) { return null; } }\n\
               class Node { public int mV; }\n\
               class Program {\n\
               \tpublic static int32 Main() {\n\
               \t\tint32 notAlloc = 3;\n\
               \t\tOnlyAlloc oa = scope .();\n\
               \t\tNode a = new:notAlloc Node();\n\
               \t\tNode b = new:missing Node();\n\
               \t\tint32[] c = new:oa int32[4];\n\
               \t\tNode d = new:oa Node();\n\
               \t\tdelete:oa d;\n\
               \t\treturn 0;\n\
               \t}\n\
               }\n";
    let (unit, pdiags) = parse_file(src, FileId(0));
    assert!(pdiags.is_empty(), "parse diagnostics: {pdiags:?}");
    let files = [SourceFile {
        file: FileId(0),
        src,
        unit: &unit,
        name: "alloc.bf",
    }];
    let (_module, emit) = newbf_comptime::run_emission(&files).expect("emission returns Ok");
    let d = &emit.diagnostics;
    let has = |line: &str, text: &str| d.iter().any(|m| m.contains(line) && m.contains(text));
    assert!(has("alloc.bf:7", "`notAlloc` is not an allocator"), "{d:?}");
    assert!(has("alloc.bf:8", "no allocator named `missing`"), "{d:?}");
    assert!(has("alloc.bf:9", "cannot allocate this through `oa`"), "{d:?}");
    assert!(!has("alloc.bf:10", "oa"), "{d:?}");
    assert!(has("alloc.bf:11", "`oa` has no `Free(void*)` method"), "{d:?}");
}

/// N23 made a run-time `Type` compared with `typeof` of a non-class type a
/// diagnostic (every non-class type shared one sentinel `Type`). N32: each
/// primitive has its own `Type`, so the comparison compiles cleanly (its
/// value is checked by `reflect_value_types.bf`).
#[test]
fn typeof_non_class_runtime_compare_compiles() {
    let src = "class Program {\n\
               \tpublic static int32 Main() {\n\
               \t\tType t = typeof(int32);\n\
               \t\treturn (t == typeof(float)) ? 1 : 0;\n\
               \t}\n\
               }\n";
    let (unit, pdiags) = parse_file(src, FileId(0));
    assert!(pdiags.is_empty(), "parse diagnostics: {pdiags:?}");
    let files = [SourceFile {
        file: FileId(0),
        src,
        unit: &unit,
        name: "tyof.bf",
    }];
    let (module, emit) = newbf_comptime::run_emission(&files).expect("emission returns Ok");
    assert!(emit.diagnostics.is_empty() && module.diagnostics.is_empty(), "{:?} {:?}", emit.diagnostics, module.diagnostics);
    assert!(module.value_types.iter().any(|v| v.name == "int32") && module.value_types.iter().any(|v| v.name == "float"));
}

/// N23: `foreach` over a collection NewBF cannot iterate is a diagnostic. It
/// used to skip the loop body without a word. (N24: a fixed-size array, the
/// first example, iterates now; a struct with no enumerator stands in.)
#[test]
fn foreach_over_non_iterable_is_a_diagnostic() {
    let src = "struct Pt { public int mX; }\nclass Program {\n\
               \tpublic static int32 Main() {\n\
               \t\tPt a = default;\n\
               \t\tint s = 0;\n\
               \t\tfor (let v in a) { s += v; }\n\
               \t\treturn (int32)s;\n\
               \t}\n\
               }\n";
    let (unit, pdiags) = parse_file(src, FileId(0));
    assert!(pdiags.is_empty(), "parse diagnostics: {pdiags:?}");
    let files = [SourceFile {
        file: FileId(0),
        src,
        unit: &unit,
        name: "iter.bf",
    }];
    let (_module, emit) = newbf_comptime::run_emission(&files).expect("emission returns Ok");
    assert!(
        emit.diagnostics.iter().any(|d| d.contains("iter.bf:6") && d.contains("cannot iterate over `a`")),
        "{:?}",
        emit.diagnostics
    );
}

/// N34: constructor arguments no constructor takes are a diagnostic. `new`
/// used to run no constructor then, leaving every field zero.
#[test]
fn constructor_arguments_that_fit_nothing_are_a_diagnostic() {
    let src = "class Box {\n\tpublic int mV;\n\tpublic this(int v) { mV = v; }\n}\nclass Program {\n\
               \tpublic static int32 Main() {\n\
               \t\tBox b = scope Box(1, 2);\n\
               \t\treturn (int32)b.mV;\n\
               \t}\n\
               }\n";
    let (unit, pdiags) = parse_file(src, FileId(0));
    assert!(pdiags.is_empty(), "parse diagnostics: {pdiags:?}");
    let files = [SourceFile { file: FileId(0), src, unit: &unit, name: "ctor.bf" }];
    let (_module, emit) = newbf_comptime::run_emission(&files).expect("emission returns Ok");
    assert!(
        emit.diagnostics.iter().any(|d| d.contains("ctor.bf:7") && d.contains("`Box` takes 1 argument, not 2")),
        "{:?}",
        emit.diagnostics
    );
}

/// N34: a `var` field whose initializer does not say its type is a diagnostic;
/// it used to become a pointer.
#[test]
fn var_field_of_unknown_type_is_a_diagnostic() {
    let src = "class Box {\n\tpublic var mV = F();\n\tstatic float F() { return 1; }\n}\nclass Program {\n\
               \tpublic static int32 Main() {\n\
               \t\tBox b = scope Box();\n\
               \t\treturn (int32)b.mV;\n\
               \t}\n\
               }\n";
    let (unit, pdiags) = parse_file(src, FileId(0));
    assert!(pdiags.is_empty(), "parse diagnostics: {pdiags:?}");
    let files = [SourceFile { file: FileId(0), src, unit: &unit, name: "field.bf" }];
    let (_module, emit) = newbf_comptime::run_emission(&files).expect("emission returns Ok");
    assert!(
        emit.diagnostics.iter().any(|d| d.contains("field.bf:2") && d.contains("cannot tell the type of the field")),
        "{:?}",
        emit.diagnostics
    );
}

/// N27: the JIT, rooted at the entry, compiles only what Main reaches. A
/// corlib function the program never calls (`Math.Max`) is in the lowered
/// module but absent from the module the JIT compiles; the program still runs.
#[test]
fn jit_drops_unreached_corlib_functions() {
    let src = "using System;\nclass Program {\n\tpublic static int32 Main() {\n\t\tConsole.WriteLine(\"pruned\");\n\t\treturn Math.Abs(-7);\n\t}\n}\n";
    let (unit, pdiags) = parse_file(src, FileId(0));
    assert!(pdiags.is_empty(), "parse diagnostics: {pdiags:?}");
    let files = [SourceFile { file: FileId(0), src, unit: &unit, name: "prune.bf" }];
    let (mut module, _) = newbf_comptime::run_emission(&files).expect("emission");
    newbf_comptime::fold_comptime(&mut module).expect("fold");
    assert!(
        module.funcs.iter().any(|f| !f.is_extern && f.name == "Math.Max"),
        "the lowered module has the whole corlib"
    );
    let kept = newbf_llvm::jit_defined_functions(&module, &["Program.Main"]).expect("jit module");
    assert!(kept.iter().any(|n| n == "Program.Main"), "the entry is kept");
    assert!(kept.iter().any(|n| n.starts_with("Math.Abs")), "a reached corlib function is kept: {kept:?}");
    assert!(!kept.iter().any(|n| n == "Math.Max"), "an unreached corlib function was JIT-compiled");
    let defined = module.funcs.iter().filter(|f| !f.is_extern).count();
    assert!(kept.len() * 4 < defined, "{} of {defined} functions kept", kept.len());
    let jit = OrcJit::from_ir_entry(&module, &["Program.Main"]).expect("jit builds");
    assert!(jit.lookup("Math.Max").is_none(), "an unreached function resolves");
    let addr = jit.lookup("Program.Main").expect("Program.Main resolves");
    // SAFETY: `static int32 Main()`.
    let main: extern "C" fn() -> i32 = unsafe { std::mem::transmute(addr) };
    assert_eq!(main(), 7);
}
