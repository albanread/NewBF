//! N38: the arguments of a program, under `run` and in a compiled one.

use std::process::Command;

const ARGS: [&str; 3] = ["one", "2 x", ""];

#[test]
fn main_takes_the_arguments() {
    let driver = env!("CARGO_BIN_EXE_newbf-driver");
    let prog = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../beef-tests/driver/main_args.bf");
    let run = Command::new(driver).args(["run", prog]).args(ARGS).status().expect("driver runs");
    assert_eq!(run.code(), Some(43), "newbf-driver run");
    let none = Command::new(driver).args(["run", prog]).status().expect("driver runs");
    assert_eq!(none.code(), Some(1), "newbf-driver run without arguments");

    let exe = std::env::temp_dir().join(format!("newbf_main_args_{}", std::process::id()));
    newbf_llvm::build_runtime_for_tests();
    let built = Command::new(driver).args(["compile", prog, "-o"]).arg(&exe).output().expect("driver runs");
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
    let out = Command::new(&exe).args(ARGS).status().expect("program runs");
    let _ = std::fs::remove_file(&exe);
    let _ = std::fs::remove_file(exe.with_extension("o"));
    assert_eq!(out.code(), Some(43), "compiled");
}
