//! `aot_parity` — JIT-vs-AOT parity for the live memory guard (MS-T3b, the
//! final wave-2 task; memory-safety.md §8 "Track A — JIT vs AOT parity", §A7).
//!
//! MS-T3a made the guard live in the **JIT** host (`guard_corpus` proves
//! uaf→AV, double_free→abort, no_leak→clean via the child-process runner).
//! MS-T3b makes it live in **AOT** too: `aot.rs::link_executable` links the
//! `newbf-runtime` staticlib, and `emit_module_aot` plants a `.CRT$XCU` guard
//! bootstrap (install crash handler + set guard mode + register the alloc-site
//! table) that runs BEFORE the program's `main`. This harness compiles two
//! guard-corpus programs to **real AOT executables** and inspects their exit
//! codes — the AOT analog of the JIT `guard_corpus` gate.
//!
//! ## Why child processes (same R4 reason as guard_corpus)
//! The guard's deliberate `abort()` (and any fault) *terminates the process*.
//! Here the program IS a separate spawned `.exe`, so its abort kills the child,
//! not this test — and we read the child's exit status.
//!
//! ## Exit-code classification (Windows x64, matching guard_corpus.rs)
//!   * **clean**       → the program's own `i32` return value (a normal exit).
//!   * **guard abort** → `std::process::abort()` fail-fasts via `__fastfail`,
//!                       exiting `0xC0000409` (`STATUS_STACK_BUFFER_OVERRUN`).
//!
//! ## What this proves
//!   * **debug double_free AOT → aborts** (non-zero abort status): the linked
//!     runtime's ledger + the `.CRT$XCU` bootstrap that set Stomp mode are LIVE
//!     in the shipped binary — a double-free hits the tombstone and aborts.
//!   * **no_leak_balanced AOT → clean exit** (the program's return value, not a
//!     crash): the runtime staticlib link + bootstrap do NOT break a correct
//!     program (CRT init preserved; balanced new/delete runs to completion).

#![cfg(any(all(windows, target_arch = "x86_64"), unix))]

use std::path::PathBuf;
use std::process::Command;

use newbf_lexer::FileId;
use newbf_llvm::{emit_object, link_executable};
use newbf_parser::parse_file;
use newbf_sema::SourceFile;

/// `STATUS_STACK_BUFFER_OVERRUN` (0xC0000409) — the status `std::process::abort`
/// fail-fasts with on Windows x64; the guard's double/wild-free abort path.
/// (Same constant the JIT `guard_corpus` harness asserts.)
const GUARD_ABORT: i32 = 0xC000_0409_u32 as i32; // -1073740791
/// `STATUS_ACCESS_VIOLATION` (0xC0000005) — a faulting child (not expected for
/// these two programs, used only to give a clearer assertion message).
const ACCESS_VIOLATION: i32 = 0xC000_0005_u32 as i32; // -1073741819

fn guard_corpus_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../beef-tests/guard-corpus")
}

/// Compile `file` (a guard-corpus `.bf`) to a native AOT `.exe` via the real
/// `emit_object` + `link_executable` path (the runtime staticlib + the
/// `.CRT$XCU` guard bootstrap come in here), run it as a child, and return its
/// exit code. Mirrors how the `newbf-llvm` AOT tests build+run an exe, but on a
/// real `.bf` driven through the full parse → emit → AOT pipeline.
fn compile_and_run_aot(file: &str) -> i32 {
    let path = guard_corpus_dir().join(file);
    let src = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));

    let (unit, pdiags) = parse_file(&src, FileId(0));
    assert!(pdiags.is_empty(), "{file}: parse diagnostics: {pdiags:?}");
    let files = [SourceFile {
        file: FileId(0),
        src: &src,
        unit: &unit,
        name: file,
    }];
    // Same front of the pipeline as the JIT harness; the generator-free guard
    // programs take the no-op emission fast path.
    let (mut module, _emit) =
        newbf_comptime::run_emission(&files).expect("comptime emission succeeds");
    // The lowered entry is `Program.Main`, but the CRT's `mainCRTStartup` calls a
    // C `main`. Add the same thin `i32 main()` stub forwarding to `*.Main` that
    // the driver's `compile` command emits, so the exe links + its exit code is
    // `Main`'s return value.
    add_main_stub(&mut module);

    // Per-process-unique temp paths so parallel test binaries don't clash.
    let dir = std::env::temp_dir();
    let pid = std::process::id();
    let stem = file.replace('.', "_");
    let (obj, exe) = temp_paths(&dir, &format!("newbf_aotpar_{pid}_{stem}"));

    emit_object(&module, &obj).expect("emit object");
    newbf_llvm::build_runtime_for_tests();
    link_executable(&[&obj], &exe, &[]).expect("link exe");

    let status = Command::new(&exe)
        .status()
        .unwrap_or_else(|e| panic!("{file}: run {}: {e}", exe.display()));
    let code = portable_code(&status)
        .unwrap_or_else(|| panic!("{file}: child terminated without an exit code: {status:?}"));

    let _ = std::fs::remove_file(&obj);
    let _ = std::fs::remove_file(&exe);
    let _ = std::fs::remove_file(format!("{}.map", exe.display()));
    code
}

/// Emit a C `i32 main()` entry stub forwarding to the Beef entry point (a
/// lowered `*.Main` function) so the linked exe has the CRT-expected entry and
/// its exit code is `Main`'s return value. A copy of the driver `compile`
/// command's `add_main_stub` (newbf-driver/src/main.rs) — the parity test drives
/// the same AOT path the driver does.
fn add_main_stub(module: &mut newbf_ir::Module) {
    use newbf_ir::{FunctionBuilder, IrType, Value};

    let entry = module
        .funcs
        .iter()
        .find(|f| !f.is_extern && f.name.ends_with(".Main"))
        .map(|f| (f.name.clone(), f.ret));

    let mut f = FunctionBuilder::new("main", vec![], IrType::I32);
    let code = match entry {
        Some((name, ret)) => {
            let r = f.call(name, vec![], ret);
            match ret {
                IrType::I32 => r,
                // N42: `static int Main`, as the driver does.
                IrType::I64 => f.cast(newbf_ir::CastKind::Trunc, r, IrType::I32),
                _ => Value::int(0, IrType::I32),
            }
        }
        None => Value::int(0, IrType::I32),
    };
    f.ret(Some(code));
    module.add_function(f.finish());
}

/// **Debug AOT parity (Stomp).** `double_free.bf` compiled AOT → the guard
/// bootstrap (debug compiler ⇒ Stomp mode) is live in the binary, so the second
/// `delete` hits the ledger tombstone and the guard `abort()`s. The exe must
/// exit with the guard-abort status, NOT a clean 0.
///
/// (Debug-only: a release build of the compiler ships Thunk mode — plain
/// malloc/free — where a double-free does not abort. The wave gate is the live
/// guard, which a debug toolchain provides.)
#[test]
#[cfg(debug_assertions)]
fn double_free_aot_aborts() {
    let code = compile_and_run_aot("double_free.bf");
    assert_eq!(
        code, GUARD_ABORT,
        "double_free AOT: expected guard abort ({GUARD_ABORT:#010x} = {GUARD_ABORT}), \
         got {code} ({:#010x}). The linked runtime staticlib + the .CRT$XCU Stomp \
         bootstrap must make a double-free abort in the shipped binary.",
        code as u32
    );
    assert_ne!(code, 0, "double_free AOT must not exit cleanly");
    assert_ne!(
        code, ACCESS_VIOLATION,
        "double_free AOT is a deliberate guard abort, not a fault"
    );
}

/// **Clean AOT parity.** `no_leak_balanced.bf` compiled AOT → a balanced
/// new/delete runs to completion and the exe exits cleanly with the program's
/// own return value (`r = p.value = 7`), NOT a crash/abort. This proves the
/// runtime staticlib link + the `.CRT$XCU` bootstrap (and thus the preserved CRT
/// init) do not break a correct program — in Stomp (debug) or Thunk (release).
#[test]
fn no_leak_balanced_aot_exits_clean() {
    let code = compile_and_run_aot("no_leak_balanced.bf");
    // The program returns `r` = the node's `value` field (7). A clean exit means
    // the exit code equals that return value — definitively not a fault/abort.
    assert_eq!(
        code, 7,
        "no_leak_balanced AOT: expected a clean exit with the program's return \
         value (7), got {code} ({:#010x}). The runtime link + guard bootstrap must \
         not break a correct program (CRT init preserved).",
        code as u32
    );
    assert_ne!(code, GUARD_ABORT, "no_leak_balanced must not abort");
    assert_ne!(code, ACCESS_VIOLATION, "no_leak_balanced must not fault");
}

/// `<stem>.obj`/`<stem>.exe` on Windows, `<stem>.o`/`<stem>` on POSIX.
fn temp_paths(dir: &std::path::Path, stem: &str) -> (PathBuf, PathBuf) {
    let obj = dir.join(format!("{stem}.{}", newbf_llvm::obj_extension()));
    let exe = match newbf_llvm::exe_extension() {
        "" => dir.join(stem),
        ext => dir.join(format!("{stem}.{ext}")),
    };
    (obj, exe)
}

/// The child's outcome as a Windows-style code: the exit status on Windows; on
/// POSIX a SIGSEGV/SIGBUS death maps to [`ACCESS_VIOLATION`] and SIGABRT to
/// [`GUARD_ABORT`] (the POSIX guard dies by signal, see `guard_corpus.rs`).
fn portable_code(status: &std::process::ExitStatus) -> Option<i32> {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt as _;
        #[cfg(target_vendor = "apple")]
        const SIGBUS: i32 = 10;
        #[cfg(not(target_vendor = "apple"))]
        const SIGBUS: i32 = 7;
        match status.signal() {
            Some(11) => return Some(ACCESS_VIOLATION),
            Some(s) if s == SIGBUS => return Some(ACCESS_VIOLATION),
            Some(6) => return Some(GUARD_ABORT),
            Some(_) => return None,
            None => {}
        }
    }
    status.code()
}

fn run_corpus_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../beef-tests/run-corpus")
}

/// **AOT ≡ JIT across the whole run corpus.** Each program is compiled to a
/// native executable (object + runtime staticlib + the platform linker) and
/// run; it must exit with its `// expect: N` value (low 8 bits on POSIX, where
/// an exit status is a byte) and print exactly what the same program prints
/// when JIT-run by `guard_runner` (same Stomp guard, same corlib). This is the
/// "an AOT program prints what its JIT run printed" gate, on every host.
#[test]
fn aot_matches_jit_across_run_corpus() {
    // The compiler runs on a program's main thread, which has 8 MB where a
    // test's has 2: `n44_deep.bf` nests forty calls.
    std::thread::Builder::new().stack_size(8 << 20).spawn(parity).unwrap().join().unwrap();
}

fn parity() {
    let dir = run_corpus_dir();
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("read {}: {e}", dir.display()))
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|x| x.to_str()) == Some("bf"))
        .collect();
    paths.sort();
    assert!(!paths.is_empty());

    let tmp = std::env::temp_dir();
    let pid = std::process::id();
    let runner = env!("CARGO_BIN_EXE_guard_runner");
    let mut failures = Vec::new();
    for path in &paths {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let src = std::fs::read_to_string(path).unwrap();
        let expect: i32 = src
            .lines()
            .find_map(|l| l.trim().strip_prefix("// expect:").and_then(|n| n.trim().parse().ok()))
            .unwrap_or_else(|| panic!("{name}: missing `// expect: N`"));

        // JIT run (child process, so its stdout is capturable on every OS).
        let jit = Command::new(runner).arg("run").arg(path).output().expect("spawn guard_runner");
        if !jit.status.success() {
            failures.push(format!("{name}: JIT run failed: {:?}", jit.status));
            continue;
        }

        // AOT build + run.
        let (unit, pdiags) = parse_file(&src, FileId(0));
        assert!(pdiags.is_empty(), "{name}: parse diagnostics: {pdiags:?}");
        let files = [SourceFile { file: FileId(0), src: &src, unit: &unit, name: &name }];
        let (mut module, _emit) =
            newbf_comptime::run_emission(&files).expect("comptime emission succeeds");
        newbf_comptime::fold_comptime(&mut module).expect("comptime fold succeeds");
        add_main_stub(&mut module);
        let stem = format!("newbf_aotcorpus_{pid}_{}", name.replace('.', "_"));
        let (obj, exe) = temp_paths(&tmp, &stem);
        if let Err(e) = emit_object(&module, &obj) {
            failures.push(format!("{name}: emit object: {e}"));
            continue;
        }
        newbf_llvm::build_runtime_for_tests();
        if let Err(e) = link_executable(&[&obj], &exe, &[]) {
            failures.push(format!("{name}: link: {e}"));
            let _ = std::fs::remove_file(&obj);
            continue;
        }
        let aot = Command::new(&exe).output().expect("run AOT exe");
        let _ = std::fs::remove_file(&obj);
        let _ = std::fs::remove_file(&exe);
        let _ = std::fs::remove_file(format!("{}.map", exe.display()));

        let want = if cfg!(windows) { Some(expect) } else { Some(expect & 0xFF) };
        if aot.status.code() != want {
            failures.push(format!(
                "{name}: AOT exit {:?}, expected {want:?}; stderr: {}",
                aot.status,
                String::from_utf8_lossy(&aot.stderr)
            ));
        }
        if aot.stdout != jit.stdout {
            failures.push(format!(
                "{name}: AOT stdout {:?} != JIT stdout {:?}",
                String::from_utf8_lossy(&aot.stdout),
                String::from_utf8_lossy(&jit.stdout)
            ));
        }
    }
    eprintln!(
        "aot-parity: {}/{} run-corpus programs AOT-built with JIT-identical output",
        paths.len() - failures.len(),
        paths.len()
    );
    assert!(failures.is_empty(), "{} AOT/JIT mismatches:\n{}", failures.len(), failures.join("\n"));
}
