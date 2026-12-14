//! N47: a check while somebody types. Programs of the corpora, cut off at some
//! point or without one of their tokens, are checked: it ends, does not panic,
//! and gives each mistake a place. (`src/bin/half_written.rs` is the same with
//! as many cases as there is time for.)

use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

use newbf_tests::half_written::{cases, check};

#[test]
fn half_written_programs_are_checked() {
    let corpora = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../beef-tests");
    let mut all = Vec::new();
    for (dir, every) in [("run-corpus", 11), ("refuse-corpus", 3)] {
        let mut files: Vec<PathBuf> = std::fs::read_dir(corpora.join(dir)).expect("the corpus").flatten().map(|e| e.path()).collect();
        files.retain(|p| p.extension().is_some_and(|x| x == "bf"));
        files.sort();
        for p in files.iter().step_by(every) {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            let src = std::fs::read_to_string(p).expect("readable");
            all.extend(cases(&src, 1).into_iter().map(|c| (name.clone(), c)));
        }
    }
    assert!(all.len() > 180);
    // Those that once ended the compiler, or had no end.
    for src in [
        "class P { static void M(int a) {} static void Main() { M(..",
        "class P { static int F<T>(T x) where ",
        "class",
        "class P { static void Main() { let s = \"a\\",
        "namespace A { struct",
    ] {
        all.push(("half.bf".into(), newbf_tests::half_written::Case { what: format!("{src:?}"), text: src.into() }));
    }
    let mut wrong = Vec::new();
    for (name, case) in all {
        let (tell, told) = mpsc::channel();
        let (file, text) = (name.clone(), case.text);
        let work = move || {
            let _ = tell.send(check(&text, &file));
        };
        let one = std::thread::Builder::new().stack_size(64 << 20).spawn(work).unwrap();
        match told.recv_timeout(Duration::from_secs(60)) {
            Ok(bad) => wrong.extend(bad.into_iter().map(|b| format!("{name} {}: {b}", case.what))),
            Err(mpsc::RecvTimeoutError::Timeout) => panic!("{name} {}: no end", case.what),
            Err(_) => {
                let _ = one.join();
                wrong.push(format!("{name} {}: a panic", case.what));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
