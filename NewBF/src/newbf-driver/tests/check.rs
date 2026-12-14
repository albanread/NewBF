//! N47: `newbf-driver check`: each mistake with its file, line and column,
//! also where a `[Comptime]` method of the program ends the process.

use std::process::Command;

fn check(name: &str, src: &str) -> (Option<i32>, String) {
    let path = std::env::temp_dir().join(format!("newbf_check_{}_{name}.bf", std::process::id()));
    std::fs::write(&path, src).expect("write");
    let out = Command::new(env!("CARGO_BIN_EXE_newbf-driver")).arg("check").arg(&path).output().expect("runs");
    let _ = std::fs::remove_file(&path);
    (out.status.code(), String::from_utf8_lossy(&out.stdout).replace(&path.display().to_string(), "a.bf"))
}

#[test]
fn mistakes_have_their_places() {
    let (code, said) = check("right", "class Program { public static int32 Main() { return 0; } }\n");
    assert_eq!((code, said.as_str()), (Some(0), ""));
    let (code, said) = check("wrong", "class Program {\n\tpublic static int32 Main() {\n\t\tint a = \"s\";\n\t\treturn Foo(;\n\t}\n}\n");
    assert_eq!(code, Some(1), "{said}");
    let lines: Vec<&str> = said.lines().collect();
    assert!(lines.len() == 2 && lines[0].starts_with("a.bf:3:11: error: cannot convert") && lines[1].starts_with("a.bf:4:14: error: "), "{said}");
}

#[cfg(unix)]
#[test]
fn a_comptime_method_that_goes_wrong_is_a_mistake() {
    for (name, body, want) in [
        ("null", "String s = null; s.Append(\"x\");", "a null pointer"),
        ("endless", "int i = 0; while (i < 10) { }", "it did not end in time"),
    ] {
        let src = format!(
            "using System;\nclass Program {{\n\t[Comptime, OnCompile(.TypeInit)] static void Gen() {{ {body} Compiler.EmitTypeBody(typeof(Self), \"static int X() => 4;\"); }}\n\tpublic static int32 Main() {{ return 0; }}\n}}\n"
        );
        let (code, said) = check(name, &src);
        assert_eq!(code, Some(1), "{said}");
        assert!(said.starts_with("a.bf:3:2: error: the [Comptime] method `Program.Gen` stopped: ") && said.contains(want), "{said}");
    }
}
