//! N48: what an editor asks, of programs of the corpora: a part of what
//! `src/bin/editor_check.rs` does with all of them.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use newbf_llvm::GuardMode;
use newbf_tests::half_written::{Case, cases};
use newbf_tests::names::{faults, names};
use newbf_tests::rename::{self, may_be_refused, renamed, word};
use newbf_tests::run::{expected, run_named};
use newbf_tests::typed;

/// Every `every`th program of a corpus: its name and its text.
fn programs(dir: &str, every: usize) -> Vec<(String, String)> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../beef-tests").join(dir);
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir).expect("the corpus").flatten().map(|e| e.path()).collect();
    files.retain(|p| p.extension().is_some_and(|x| x == "bf"));
    files.sort();
    let all = files.into_iter().step_by(every);
    all.map(|p| (p.file_name().unwrap().to_string_lossy().into_owned(), std::fs::read_to_string(p).unwrap())).collect()
}

/// The programs nest deep, and a debug build takes much room.
fn with_room(f: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new().stack_size(256 << 20).spawn(f).unwrap().join().unwrap();
}

#[test]
fn the_declaration_of_every_name() {
    with_room(|| {
        let (mut all, mut none, mut wrong) = (0, 0, Vec::new());
        for (name, src) in programs("run-corpus", 5) {
            let n = names(&src, &name);
            all += n.all;
            none += n.none.len();
            wrong.extend(n.wrong.iter().map(|(l, c, w, is)| format!("{name}:{l}:{c}: `{w}` is {is}")));
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
        assert!(all > 20_000 && none * 50 < all, "{none} of {all}");
    });
}

#[test]
fn the_checker_alone_says_nothing_else() {
    with_room(|| {
        let mut wrong = Vec::new();
        let mut all = 0;
        for (name, src) in programs("refuse-corpus", 1) {
            let (n, bad) = faults(&src, &name);
            all += n;
            wrong.extend(bad);
        }
        assert!(all > 500);
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    });
}

#[test]
fn a_program_with_another_name_in_it_is_the_same() {
    with_room(|| {
        newbf_llvm::set_guard_mode(GuardMode::Stomp);
        newbf_sema::set_bounds_checks(true);
        let mut done = 0;
        for (name, src) in programs("run-corpus", 37) {
            let all = rename::names(&src);
            let lo = all[(src.len() * 31) % all.len()];
            match renamed(&src, lo, "nbOther") {
                Ok(new) => {
                    let w = word(&src, lo);
                    assert_eq!(Some(run_named(&new, &name)), expected(&src), "{name}: `{w}` at {lo}");
                    newbf_llvm::guard_reset();
                    done += 1;
                }
                Err(why) => assert!(may_be_refused(&why), "{name} at {lo}: {why}"),
            }
        }
        assert!(done > 15, "{done}");
    });
}

#[test]
fn questions_where_a_program_is_cut_off() {
    with_room(|| {
        let mut all = Vec::new();
        for (dir, every) in [("run-corpus", 13), ("refuse-corpus", 5)] {
            for (name, src) in programs(dir, every) {
                all.extend(cases(&src, 1).into_iter().map(|c| (name.clone(), src.clone(), c)));
            }
        }
        assert!(all.len() > 150);
        // Those that once had no end.
        for src in ["class A { }\nclass P :", "struct S : S { }\nclass O : O.Inner { public class Inner {", "typealias X = Y;\ntypealias Y = X;\nclass A : X {"] {
            all.push(("half.bf".into(), format!("{src} "), Case { what: format!("{src:?}"), text: src.into() }));
        }
        for (name, whole, case) in all {
            let t = Instant::now();
            assert!(std::panic::catch_unwind(|| typed::ask(&whole, &case)).is_ok(), "{name} {}", case.what);
            assert!(t.elapsed() < Duration::from_secs(5), "{name} {}", case.what);
        }
    });
}
