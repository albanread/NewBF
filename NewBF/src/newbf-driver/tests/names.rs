//! N49: the names that `#if` knows, as the driver is told them: `-D`, the
//! configuration, the target.

use std::path::PathBuf;
use std::process::{Command, Output};

struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn dir(name: &str, files: &[(&str, &str)]) -> Dir {
    let dir = std::env::temp_dir().join(format!("newbf_names_{}_{name}", std::process::id()));
    for (name, text) in files {
        let p = dir.join(name);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    Dir(dir)
}

fn driver(args: &[&str], at: &std::path::Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_newbf-driver")).args(args).arg(at).env_remove("NEWBF_CHECKS").output().expect("runs")
}

/// Says which of the names it knows.
fn says(names: &[&str]) -> String {
    let one = |n: &&str| format!("#if {n}\n\t\tConsole.Write(\"{n} \");\n#endif\n");
    let all: String = names.iter().map(one).collect();
    format!("using System;\nclass Program\n{{\n\tpublic static int32 Main()\n\t{{\n{all}\t\treturn 0;\n\t}}\n}}\n")
}

#[test]
fn what_the_command_line_says() {
    let d = dir("line", &[("a.bf", &says(&["DEBUG", "RELEASE", "TEST", "BF_TEST_BUILD", "ONE", "TWO", "BF_64_BIT", "BF_RUNTIME_CHECKS"]))]);
    let out = |args: &[&str]| {
        let o = driver(args, &d.0.join("a.bf"));
        assert!(o.status.success(), "{args:?}: {}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8_lossy(&o.stdout).trim().to_string()
    };
    // (A debug driver's programs check themselves.)
    let checks = if cfg!(debug_assertions) { " BF_RUNTIME_CHECKS" } else { "" };
    assert_eq!(out(&["run"]), format!("DEBUG BF_64_BIT{checks}"));
    assert_eq!(out(&["run", "-D", "ONE", "-DTWO"]), format!("DEBUG ONE TWO BF_64_BIT{checks}"));
    assert_eq!(out(&["-D", "ONE", "run"]), format!("DEBUG ONE BF_64_BIT{checks}"));
    // One taken away; the compiler's cannot be.
    assert_eq!(out(&["run", "-D!DEBUG", "-D!BF_64_BIT"]), format!("BF_64_BIT{checks}"));
    assert_eq!(out(&["run", "--release"]), "RELEASE BF_64_BIT");
    assert_eq!(out(&["run", "--config", "Test"]), format!("TEST BF_TEST_BUILD BF_64_BIT{checks}"));
    assert_eq!(out(&["run", "--config", "Mine"]), format!("BF_64_BIT{checks}"));
    let o = driver(&["run", "-D", "A=1"], &d.0.join("a.bf"));
    assert!(!o.status.success() && String::from_utf8_lossy(&o.stderr).contains("a name is letters"));
}

#[test]
fn check_and_compile_take_them_too() {
    let src = "class Program {\n\tpublic static int32 Main() {\n#if ONE\n\t\treturn 3;\n#elif RELEASE\n#error no release\n#else\n#error what is ONE?\n#endif\n\t}\n}\n";
    let d = dir("check", &[("a.bf", src)]);
    let file = d.0.join("a.bf");
    let said = |args: &[&str]| String::from_utf8_lossy(&driver(args, &file).stdout).replace(&file.display().to_string(), "a.bf");
    // (`check` starts itself anew: that one has to be told.)
    assert_eq!(said(&["check", "-D", "ONE"]), "");
    let all = said(&["check"]);
    assert!(all.lines().next().is_some_and(|l| l == "a.bf:8:1: error: what is ONE?"), "{all}");
    let all = said(&["check", "--release"]);
    assert!(all.lines().next().is_some_and(|l| l == "a.bf:6:1: error: no release"), "{all}");
    if cfg!(unix) {
        let exe = d.0.join("prog");
        let o = driver(&["compile", "-DONE", "-o", exe.to_str().unwrap()], &file);
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        assert_eq!(Command::new(&exe).status().unwrap().code(), Some(3));
    }
}

/// An object for another system than this one has that system's branches, the
/// project's and the corlib's too; a program that is run has this one's.
#[test]
fn the_target_is_not_the_host() {
    let names = ["BF_PLATFORM_LINUX", "BF_PLATFORM_MACOS", "BF_PLATFORM_WINDOWS", "BF_MACHINE_X64", "BF_MACHINE_AARCH64", "FOR_LINUX", "FOR_MAC", "FOR_WINDOWS"];
    let toml = "[Configs.Debug.Linux64]\nPreprocessorMacros = [\"FOR_LINUX\"]\n[Configs.Debug.macOS]\nPreprocessorMacros = [\"FOR_MAC\"]\n[Configs.Debug.Win64]\nPreprocessorMacros = [\"FOR_WINDOWS\"]\n";
    let d = dir("cross", &[("P/BeefProj.toml", toml), ("P/src/Program.bf", &says(&names))]);
    let exe = d.0.join("prog");
    for (target, want) in [
        ("x86_64-unknown-linux-musl", ["BF_PLATFORM_LINUX", "BF_MACHINE_X64", "FOR_LINUX"]),
        ("aarch64-unknown-linux-musl", ["BF_PLATFORM_LINUX", "BF_MACHINE_AARCH64", "FOR_LINUX"]),
        ("arm64-apple-macosx14.0.0", ["BF_PLATFORM_MACOS", "BF_MACHINE_AARCH64", "FOR_MAC"]),
    ] {
        // (The object is what is wanted: the driver leaves it when the link fails.)
        let built = Command::new(env!("CARGO_BIN_EXE_newbf-driver"))
            .env("NEWBF_TARGET", target)
            .env("NEWBF_CC", "false")
            .args(["compile", "-o"])
            .args([&exe, &d.0.join("P")])
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&built.stderr);
        assert!(said.contains("link failed"), "{target}: {said}");
        let object = std::fs::read(exe.with_extension(if cfg!(windows) { "obj" } else { "o" })).expect("an object");
        let there = |n: &&&str| object.windows(n.len() + 1).any(|w| w[..n.len()] == *n.as_bytes() && w[n.len()] == b' ');
        assert_eq!(names.iter().filter(there).copied().collect::<Vec<_>>(), want, "{target}");
    }
    let ran = Command::new(env!("CARGO_BIN_EXE_newbf-driver")).env("NEWBF_TARGET", "riscv64-unknown-none").arg("run").arg(d.0.join("P")).output().unwrap();
    let said = String::from_utf8_lossy(&ran.stdout);
    let here = match std::env::consts::OS {
        "linux" => "BF_PLATFORM_LINUX",
        "macos" => "BF_PLATFORM_MACOS",
        _ => "BF_PLATFORM_WINDOWS",
    };
    assert!(said.starts_with(here), "{said} {}", String::from_utf8_lossy(&ran.stderr));
}
