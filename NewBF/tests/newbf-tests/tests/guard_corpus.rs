//! `guard_corpus` — the child-process memory-guard harness (MS-T3, the marquee
//! deliverable; memory-safety.md R4 / §8 "Track A — guard_corpus").
//!
//! ## Why a child process (R4)
//! A memory fault or the guard's deliberate `abort()` *terminates the process*:
//! the SEH filter returns `EXCEPTION_CONTINUE_SEARCH`, so a UAF propagates to
//! WER and kills the runner (memory-safety.md §2, §7). The in-process,
//! value-checking run-corpus therefore CANNOT observe a UAF or a double-free —
//! it would die with the program. The ONLY way to *observe* the guard is to run
//! each program in a spawned child (`guard_runner`, the binary in this package)
//! in Stomp mode with the crash handler installed, and have THIS parent inspect
//! the child's exit code / crash status.
//!
//! ## Exit-code classification (observed empirically on Windows x64)
//! `std::process::ExitStatus::code()` returns the raw process exit status:
//!   * **clean**           → `0`.
//!   * **ACCESS_VIOLATION** → `0xC0000005` as i32 = `-1073741819` (the page is
//!                            decommitted + quarantined; the post-delete load
//!                            faults at the offending instruction).
//!   * **guard abort**      → `std::process::abort()` on Windows fail-fasts via
//!                            `__fastfail`, exiting `0xC0000409`
//!                            (`STATUS_STACK_BUFFER_OVERRUN`) as i32 =
//!                            `-1073740791`. (NOT the C `abort()` code 3 / 134 —
//!                            Rust's abort is a fail-fast on this target; we
//!                            match the observed value.)
//!   * **leak**             → the `leakcheck` runner exits `LEAK_EXIT` (42) when
//!                            `live_count() != 0` after a balanced run.
//!
//! These three behaviors — UAF faults, double-free aborts, balanced run leaves
//! the ledger at zero — ARE the MS first-slice milestone proof.

//! ## POSIX (macOS / Linux)
//! The same three behaviours, observed as signals: a UAF load on a quarantined
//! `PROT_NONE` page dies by **SIGSEGV** (Linux) or **SIGBUS** (macOS), after
//! the runtime's signal handler writes the crash dump naming the freed
//! object's `new` site; a double free dies by **SIGABRT**
//! (`std::process::abort`). [`run_child`] folds these into the Windows codes
//! above so each test asserts one portable outcome.

#![cfg(any(all(windows, target_arch = "x86_64"), unix))]

use std::path::PathBuf;
use std::process::Command;

/// `STATUS_ACCESS_VIOLATION` (0xC0000005) as the i32 a faulting child reports.
const ACCESS_VIOLATION: i32 = 0xC000_0005_u32 as i32; // -1073741819
/// `STATUS_STACK_BUFFER_OVERRUN` (0xC0000409) — the status `std::process::abort`
/// fail-fasts with on Windows x64; the guard's double/wild-free abort path.
const GUARD_ABORT: i32 = 0xC000_0409_u32 as i32; // -1073740791
/// Sentinel `guard_runner` exit for "ran clean but the ledger had live entries".
const LEAK_EXIT: i32 = 42;

fn guard_corpus_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../beef-tests/guard-corpus")
}

/// Spawn `guard_runner <mode> <file>` and return its exit code. Cargo sets
/// `CARGO_BIN_EXE_guard_runner` for this crate's own binary, so we drive the
/// freshly-built runner without hard-coding a target path.
fn run_child(mode: &str, file: &str) -> i32 {
    run_child_captured(mode, file).0
}

/// As [`run_child`], but also captures the child's stderr (where the guard's
/// double-free abort + the leak report write the MS-T7 named site). Returns
/// `(exit_code, stderr)`.
fn run_child_captured(mode: &str, file: &str) -> (i32, String) {
    let runner = env!("CARGO_BIN_EXE_guard_runner");
    let path = guard_corpus_dir().join(file);
    let out = Command::new(runner)
        .arg(mode)
        .arg(&path)
        .output()
        .unwrap_or_else(|e| panic!("spawn {runner} {mode} {}: {e}", path.display()));
    let code = portable_code(&out.status)
        .unwrap_or_else(|| panic!("{file}: child terminated without an exit code: {:?}", out.status));
    (code, String::from_utf8_lossy(&out.stderr).into_owned())
}

/// The child's outcome as a Windows-style code: the exit status itself on
/// Windows; on POSIX a SIGSEGV/SIGBUS death maps to [`ACCESS_VIOLATION`] and a
/// SIGABRT death to [`GUARD_ABORT`].
fn portable_code(status: &std::process::ExitStatus) -> Option<i32> {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt as _;
        const SIGSEGV: i32 = 11;
        const SIGABRT: i32 = 6;
        #[cfg(target_vendor = "apple")]
        const SIGBUS: i32 = 10;
        #[cfg(not(target_vendor = "apple"))]
        const SIGBUS: i32 = 7;
        match status.signal() {
            Some(SIGSEGV) | Some(SIGBUS) => return Some(ACCESS_VIOLATION),
            Some(SIGABRT) => return Some(GUARD_ABORT),
            Some(_) => return None,
            None => {}
        }
    }
    status.code()
}

/// `uaf_after_delete.bf` — read a field after `delete`. The quarantined page
/// faults: the child must exit with ACCESS_VIOLATION. THIS is the observable
/// UAF the in-process harness cannot catch.
#[test]
fn uaf_after_delete_faults_with_access_violation() {
    let code = run_child("run", "uaf_after_delete.bf");
    assert_eq!(
        code, ACCESS_VIOLATION,
        "uaf_after_delete: expected ACCESS_VIOLATION ({ACCESS_VIOLATION:#010x} = {ACCESS_VIOLATION}), \
         got {code} ({:#010x})",
        code as u32
    );
}

/// `double_free.bf` — `delete` twice. The ledger tombstone is hit on the second
/// free → the guard aborts. The child must exit with the guard-abort status
/// (NOT a clean 0, NOT an access violation).
/// The POSIX fault handler's dump names a use-after-free and the `new` that
/// made the freed object (`<function> @ file:line`). (The Windows SEH filter
/// writes the same lines; this assertion is verified on POSIX hosts.)
#[cfg(unix)]
#[test]
fn uaf_report_names_the_alloc_site() {
    let (code, stderr) = run_child_captured("run", "uaf_after_delete.bf");
    assert_eq!(code, ACCESS_VIOLATION, "uaf: expected a fault; stderr:\n{stderr}");
    assert!(stderr.contains("NEWBF CRASH DUMP"), "expected a crash dump; stderr:\n{stderr}");
    assert!(stderr.contains("use-after-free"), "expected a UAF line; stderr:\n{stderr}");
    assert!(
        stderr.contains("Program.Main @ ") && stderr.contains("uaf_after_delete.bf:11"),
        "UAF report must name `Program.Main @ uaf_after_delete.bf:11`; stderr:\n{stderr}"
    );
}

#[test]
fn double_free_aborts_via_guard() {
    let code = run_child("run", "double_free.bf");
    assert_eq!(
        code, GUARD_ABORT,
        "double_free: expected guard abort ({GUARD_ABORT:#010x} = {GUARD_ABORT}), \
         got {code} ({:#010x})",
        code as u32
    );
    // Make absolutely sure we did not silently succeed or merely fault.
    assert_ne!(code, 0, "double_free must not exit cleanly");
    assert_ne!(code, ACCESS_VIOLATION, "double_free is an abort, not a fault");
}

/// **MS-T7 PROOF** — the double-free abort report NAMES the offending `new`'s
/// site as `<function> @ file:line`, not just an address. `double_free.bf` does
/// `Node p = new Node();` on line 12 inside `Program.Main`, so the guard's abort
/// message (written to the child's stderr) must contain `Program.Main`, the
/// source file name, and `:12`. This is the site-table → registration →
/// resolution round-trip working end-to-end (sema records the site, the backend
/// emits `__newbf_alloc_sites`, the runner registers it, the guard resolves the
/// tombstoned alloc's `site_id`).
#[test]
fn double_free_report_names_the_alloc_site() {
    let (code, stderr) = run_child_captured("run", "double_free.bf");
    assert_eq!(
        code, GUARD_ABORT,
        "double_free: expected guard abort, got {code} ({:#010x}); stderr:\n{stderr}",
        code as u32
    );
    assert!(
        stderr.contains("double free"),
        "expected a double-free abort line; stderr:\n{stderr}"
    );
    // The named site: function, file, and the `new`'s line (12).
    assert!(
        stderr.contains("Program.Main"),
        "MS-T7: abort report must name the enclosing function `Program.Main`; \
         stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("double_free.bf:12"),
        "MS-T7: abort report must name the offending `new`'s file:line \
         (double_free.bf:12); stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("Program.Main @ ") && stderr.contains(":12"),
        "MS-T7: abort report must read `<function> @ file:line`; stderr:\n{stderr}"
    );
}

/// `no_leak_balanced.bf` — balanced `new`/`delete`. The child exits cleanly AND
/// the ledger has zero live entries (the `leakcheck` runner exits 0 iff
/// `live_count() == 0`). Proves the no-false-leak side of the guard.
#[test]
fn no_leak_balanced_exits_clean_with_zero_live() {
    let code = run_child("leakcheck", "no_leak_balanced.bf");
    assert_eq!(
        code, 0,
        "no_leak_balanced: expected clean exit with ledger==0, got {code} \
         ({})",
        if code == LEAK_EXIT {
            "LEAK_EXIT — the ledger still had live allocations"
        } else {
            "unexpected exit code"
        }
    );
}

/// N14: `closure_delete_balanced.bf` — `delete` of a `new` closure frees its
/// env, `delete` of a bound method delegate does not free the object, and a
/// `scope` lambda's env is freed at scope exit: the ledger ends at zero.
#[test]
fn closure_delete_balanced_exits_clean_with_zero_live() {
    let (code, err) = run_child_captured("leakcheck", "closure_delete_balanced.bf");
    assert_eq!(code, 0, "closure_delete_balanced: expected clean exit, got {code}: {err}");
}

/// N14: `closure_leak.bf` — a `new` closure never deleted is a leak, and the
/// report names the lambda's site.
#[test]
fn closure_leak_is_reported_with_its_site() {
    let (code, err) = run_child_captured("leakcheck", "closure_leak.bf");
    assert_eq!(code, LEAK_EXIT, "closure_leak: expected LEAK_EXIT, got {code}: {err}");
    assert!(
        err.contains("Program.Main @") && err.contains("closure_leak.bf:9"),
        "closure_leak: the report should name the lambda's site, got: {err}"
    );
}

/// N15: `event_dispose_balanced.bf` — `Dispose` of an event (a local
/// `Event<D>`, a field's `~ _.Dispose()`, an `event` member on delete) frees
/// its subscribers' closure envs and its buffer: the ledger ends at zero.
#[test]
fn event_dispose_balanced_exits_clean_with_zero_live() {
    let (code, err) = run_child_captured("leakcheck", "event_dispose_balanced.bf");
    assert_eq!(code, 0, "event_dispose_balanced: expected clean exit, got {code}: {err}");
}

/// N39: a cast to a class the object is not of stops the program and names
/// the class and the line; one that holds, and one of null, go on.
#[cfg(unix)]
#[test]
fn a_cast_to_the_wrong_class_stops_the_program_and_names_its_line() {
    let src = std::fs::read_to_string(guard_corpus_dir().join("wrong_cast.bf")).expect("program");
    let dir = std::env::temp_dir();
    for (which, want) in ["", "", "", "", "Dog", "String", "INamed", "Puppy"].iter().enumerate() {
        let path = dir.join(format!("newbf_cast_{}_{which}.bf", std::process::id()));
        std::fs::write(&path, src.replace("Test(0)", &format!("Test({which})"))).expect("write");
        let out = Command::new(env!("CARGO_BIN_EXE_guard_runner")).arg("run").arg(&path).output().expect("runs");
        let _ = std::fs::remove_file(&path);
        let text = String::from_utf8_lossy(&out.stdout);
        if want.is_empty() {
            assert!(out.status.success(), "case {which} must hold, got:\n{text}");
            continue;
        }
        let msg = format!("_{which}.bf:{}: error: the object is not of type '{want}'", 18 + which);
        assert!(text.contains(&msg), "case {which}: wanted `{msg}`, got:\n{text}");
        assert!(!out.status.success(), "case {which} must stop");
    }
}

/// N38: an index outside a `T[]`, a fixed-size array, a `List`, a `Span` or a
/// `String` stops the program and names the index, the length and the line.
#[cfg(unix)]
#[test]
fn an_index_out_of_range_stops_the_program_and_names_its_line() {
    let src = std::fs::read_to_string(guard_corpus_dir().join("index_out_of_range.bf")).expect("program");
    let dir = std::env::temp_dir();
    for (which, want) in [(3, 3), (3, 3), (3, 3), (1, 1), (-1, 1), (3, 3), (3, 3), (3, 1), (4, 3), (3, 3), (3, 3), (3, 2)].iter().enumerate() {
        let path = dir.join(format!("newbf_index_{}_{which}.bf", std::process::id()));
        std::fs::write(&path, src.replace("Test(0);", &format!("Test({which});"))).expect("write");
        let out = Command::new(env!("CARGO_BIN_EXE_guard_runner")).arg("run").arg(&path).output().expect("runs");
        let _ = std::fs::remove_file(&path);
        let line = 12 + which;
        let msg = format!("_{which}.bf:{line}: error: index {} is out of range: the length is {}", want.0, want.1);
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(text.contains(&msg), "case {which}: wanted `{msg}`, got:\n{text}");
        assert!(!out.status.success(), "case {which} must stop");
    }
    // More elements written than a count known only at run time has room for.
    let path = dir.join(format!("newbf_index_{}_16.bf", std::process::id()));
    std::fs::write(&path, src.replace("Test(0);", "Test(16);")).expect("write");
    let out = Command::new(env!("CARGO_BIN_EXE_guard_runner")).arg("run").arg(&path).output().expect("runs");
    let _ = std::fs::remove_file(&path);
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("_16.bf:28: error: index 2 is out of range: the length is 2") && !out.status.success(), "case 16:\n{text}");
    // N40: the corlib's own, with or without the checks.
    for (which, msg) in [
        (12, "List.RemoveAt: no such index"),
        (13, "List: taken from an empty list"),
        (14, "Substring: the range is not in the text"),
        (15, "String.Remove: the range is not in the text"),
    ] {
        let path = dir.join(format!("newbf_index_{}_{which}.bf", std::process::id()));
        std::fs::write(&path, src.replace("Test(0);", &format!("Test({which});"))).expect("write");
        let out = Command::new(env!("CARGO_BIN_EXE_guard_runner")).arg("run").arg(&path).output().expect("runs");
        let _ = std::fs::remove_file(&path);
        let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        assert!(text.contains(msg) && !out.status.success(), "case {which}: wanted `{msg}`, got:\n{text}");
    }
}

/// A text in quotes is the program's own: every method that would change it
/// stops the program with a message, and one that leaves it as it is does not.
#[cfg(unix)]
#[test]
fn changing_a_text_constant_stops_the_program() {
    let src = std::fs::read_to_string(guard_corpus_dir().join("literal_changed.bf")).expect("program");
    let dir = std::env::temp_dir();
    for which in 0..=14 {
        let path = dir.join(format!("newbf_literal_{}_{which}.bf", std::process::id()));
        std::fs::write(&path, src.replace("Test(0);", &format!("Test({which});"))).expect("write");
        let out = Command::new(env!("CARGO_BIN_EXE_guard_runner")).arg("run").arg(&path).output().expect("runs");
        let _ = std::fs::remove_file(&path);
        let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        if which == 14 {
            assert!(text.contains("unchanged Beef pie ") && out.status.success(), "nothing is changed, got:\n{text}");
        } else {
            assert!(text.contains("a string literal cannot be changed") && !out.status.success(), "case {which} must stop, got:\n{text}");
        }
    }
}

/// N41: a `T?` without a value stops the program where its `Value` is read or
/// it is cast to a `T`; one with a value goes on.
#[cfg(unix)]
#[test]
fn a_null_value_stops_the_program() {
    let src = std::fs::read_to_string(guard_corpus_dir().join("null_value.bf")).expect("program");
    for (k, text) in [src.clone(), src.replace("Find(a, 2)", "Find(a, 8)")].iter().enumerate() {
        let path = std::env::temp_dir().join(format!("newbf_null_{}_{k}.bf", std::process::id()));
        std::fs::write(&path, text).expect("write");
        let out = Command::new(env!("CARGO_BIN_EXE_guard_runner")).arg("run").arg(&path).output().expect("runs");
        let _ = std::fs::remove_file(&path);
        let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        assert!(text.contains("Value requested for null nullable.") && !out.status.success(), "case {k} got:\n{text}");
        assert!(text.lines().any(|l| l == "1") == (k == 0) && !text.contains("not reached"), "case {k} got:\n{text}");
    }
}

/// N41: the error of a `Result` that nobody takes stops the program.
#[cfg(unix)]
#[test]
fn an_ignored_error_stops_the_program() {
    let src = std::fs::read_to_string(guard_corpus_dir().join("unhandled_result.bf")).expect("program");
    for (which, want) in ["", "", "", "Unhandled error in result", "Unhandled error in result:\n odd"].iter().enumerate() {
        let path = std::env::temp_dir().join(format!("newbf_result_{}_{which}.bf", std::process::id()));
        std::fs::write(&path, src.replace("Test(0)", &format!("Test({which})"))).expect("write");
        let out = Command::new(env!("CARGO_BIN_EXE_guard_runner")).arg("run").arg(&path).output().expect("runs");
        let _ = std::fs::remove_file(&path);
        let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        assert_eq!(out.status.success(), want.is_empty(), "case {which} got:\n{text}");
        assert!(text.contains(want), "case {which}: wanted `{want}`, got:\n{text}");
    }
}

/// N41: a fault on a thread that the program started is reported, once and
/// whole, also when several threads have one at the same time.
#[cfg(unix)]
#[test]
fn faults_on_other_threads_are_told() {
    let src = std::fs::read_to_string(guard_corpus_dir().join("thread_faults.bf")).expect("program");
    let wants = [
        "ran",
        "Program.Test @",
        "CRASH DUMP",
        "A monitor can be exited only by the thread that is in it",
        "The thread was started before",
        "Program.Test @",
        "double free",
        "A thread with AutoDelete set is deleted only by itself",
    ];
    for (which, want) in wants.iter().enumerate() {
        let path = std::env::temp_dir().join(format!("newbf_threads_{}_{which}.bf", std::process::id()));
        std::fs::write(&path, src.replace("Test(0)", &format!("Test({which})"))).expect("write");
        let out = Command::new(env!("CARGO_BIN_EXE_guard_runner")).arg("run").arg(&path).output().expect("runs");
        let _ = std::fs::remove_file(&path);
        let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        assert_eq!(out.status.success(), which == 0, "case {which} got:\n{text}");
        assert!(text.contains(want) && text.contains("\nend") == (which == 0), "case {which}: wanted `{want}`, got:\n{text}");
        let reports = text.matches("CRASH DUMP").count();
        assert_eq!(reports, usize::from(!matches!(which, 0 | 6)), "case {which} got:\n{text}");
        assert_eq!(text.matches("last freed address").count(), reports, "case {which}: a whole report, got:\n{text}");
    }
}

/// N41: a `[Comptime]` method that faults is an error at its call.
#[cfg(unix)]
#[test]
fn a_fault_at_compile_time_is_an_error_with_its_place() {
    let src = std::fs::read_to_string(guard_corpus_dir().join("comptime_fault.bf")).expect("program");
    for (k, (call, want)) in [
        ("Good(1)", ""),
        ("Fatal(2)", ""),
        ("Fatal(3)", "a null pointer, or a fatal error"),
        ("Null(1)", "a null pointer, or a fatal error"),
        ("Divide(0)", "a null pointer, or a fatal error"),
        ("Deep(1)", "a bad address, or calls without end"),
    ]
    .iter()
    .enumerate()
    {
        let path = std::env::temp_dir().join(format!("newbf_ct_{}_{k}.bf", std::process::id()));
        std::fs::write(&path, src.replace("int n = Good(1)", &format!("int n = {call}"))).expect("write");
        let out = Command::new(env!("CARGO_BIN_EXE_guard_runner")).arg("run").arg(&path).output().expect("runs");
        let _ = std::fs::remove_file(&path);
        let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        assert_eq!(out.status.code(), Some(i32::from(!want.is_empty())), "{call} got:\n{text}");
        if !want.is_empty() {
            let name = call.split('(').next().unwrap_or("");
            let msg = format!("_{k}.bf:14: error: the [Comptime] method `Program.{name}` stopped: {want}");
            assert!(text.contains(&msg) && !text.contains("CRASH"), "{call}: wanted `{msg}`, got:\n{text}");
        }
    }
}

/// N41: a division by zero names its line on every machine (Arm gives 0).
#[cfg(unix)]
#[test]
fn a_division_by_zero_stops_the_program_and_names_its_line() {
    for (k, what) in ["return 10 / z;", "int8 k = 7; k %= (int8)z; return k;", "uint32 u = 7; return u / (uint32)z;", "double d = 1; return d / z > 5 ? 0 : 1;"].iter().enumerate() {
        let path = std::env::temp_dir().join(format!("newbf_div_{}_{k}.bf", std::process::id()));
        let src = format!("using System;\nclass Program {{\n\tstatic int F(int z) {{ {what} }}\n\tpublic static int32 Main() {{ return (int32)F(0); }}\n}}\n");
        std::fs::write(&path, src).expect("write");
        let out = Command::new(env!("CARGO_BIN_EXE_guard_runner")).arg("run").arg(&path).output().expect("runs");
        let _ = std::fs::remove_file(&path);
        let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        assert_eq!(out.status.success(), k == 3, "case {k} got:\n{text}");
        assert!(k == 3 || text.contains(&format!("_{k}.bf:3: error: division by zero")), "case {k} got:\n{text}");
    }
}
