//! N46: programs of several projects. Each folder of `beef-tests/project-corpus`
//! is a Beef workspace (`BeefSpace.toml`, and a `BeefProj.toml` for each
//! project). One file of the project it starts with says `// expect: N`, what
//! `Program.Main` gives; or lines end with `// refuse: text`, as in the
//! refuse-corpus.

use std::path::{Path, PathBuf};

use newbf_lexer::FileId;
use newbf_llvm::{GuardMode, OrcJit};
use newbf_parser::parse_file;
use newbf_sema::{SourceFile, Workspace};

#[test]
fn workspaces_do_what_they_say() {
    std::thread::Builder::new().stack_size(8 << 20).spawn(whole_corpus).unwrap().join().unwrap();
}

fn whole_corpus() {
    newbf_llvm::install_crash_handler();
    newbf_llvm::set_guard_mode(GuardMode::Stomp);
    newbf_sema::set_bounds_checks(true);
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../beef-tests/project-corpus");
    let mut all: Vec<PathBuf> = std::fs::read_dir(dir).expect("project-corpus exists").flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    all.sort();
    assert!(!all.is_empty());
    for dir in &all {
        one(dir);
        newbf_llvm::guard_reset();
    }
}

fn one(dir: &Path) {
    let w = Workspace::of(dir).expect("a workspace").expect("a BeefSpace.toml");
    w.set();
    let texts: Vec<(String, String)> =
        w.files.iter().map(|p| (p.file_name().unwrap().to_string_lossy().into_owned(), std::fs::read_to_string(p).expect("readable"))).collect();
    let mut units = Vec::new();
    for (i, (name, src)) in texts.iter().enumerate() {
        let (unit, diags) = parse_file(src, FileId(i as u32));
        assert!(diags.is_empty(), "{name}: {diags:?}");
        units.push(unit);
    }
    let files: Vec<SourceFile> =
        texts.iter().zip(&units).enumerate().map(|(i, ((name, src), unit))| SourceFile { file: FileId(i as u32), src, unit, name }).collect();
    let (mut module, emit) = newbf_comptime::run_emission(&files).expect("emission succeeds");
    let mut got = emit.diagnostics.clone();
    let mut wrong = Vec::new();
    for (name, src) in &texts {
        for (i, line) in src.lines().enumerate() {
            let Some((_, want)) = line.split_once("// refuse: ") else { continue };
            let at = format!("{name}:{}: ", i + 1);
            match got.iter().position(|d| d.starts_with(&at) && d.contains(want.trim())) {
                Some(k) => drop(got.remove(k)),
                None => wrong.push(format!("{at}not refused: {}", line.trim())),
            }
        }
    }
    wrong.extend(got);
    assert!(wrong.is_empty(), "{}:\n{}", dir.display(), wrong.join("\n"));
    let Some(want) = texts.iter().find_map(|(_, s)| s.lines().find_map(|l| l.trim().strip_prefix("// expect:")?.trim().parse::<i32>().ok())) else { return };
    newbf_comptime::fold_comptime(&mut module).expect("comptime fold succeeds");
    let jit = OrcJit::from_ir_entry(&module, &["Program.Main"]).expect("jit builds");
    let addr = jit.lookup("Program.Main").expect("Program.Main resolves");
    // SAFETY: `static int32 Main()`.
    let main: extern "C" fn() -> i32 = unsafe { std::mem::transmute(addr) };
    assert_eq!(main(), want, "{}", dir.display());
}
