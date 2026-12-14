//! N9: measure NewBF against upstream Beef's own language tests.
//!
//! Upstream keeps its feature tests in `IDEHelper/Tests/src/*.bf`: static
//! `[Test]` methods that check themselves with `Test.Assert`. This tool reads
//! them from an upstream checkout (never copied into this repository), and for
//! each file compiles it with NewBF's corlib plus a minimal `Test` shim, then
//! runs every `[Test]` method under the JIT. It writes a Markdown table: file,
//! compiled?, tests passed / total, first diagnostic.
//!
//! ```sh
//! cargo run -p newbf-tests --bin upstream_tests -- \
//!     /path/to/beef-upstream/IDEHelper/Tests/src docs/UPSTREAM-TESTS.md
//! ```
//!
//! N38: as upstream's workspace does, a file is compiled together with the
//! projects its `BeefProj.toml` depends on (LibA, LibB, LibC), and the suite's
//! other test project, TestsB, is a row of its own.
//!
//! (or set `NEWBF_UPSTREAM` to the directory and omit the first argument).
//! Each file runs in a child process (`--one FILE --skip N`), so a crash or a
//! hang in one test costs that test only: the parent records it as failed and
//! restarts the child after it.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use newbf_lexer::FileId;
use newbf_llvm::{GuardMode, OrcJit};
use newbf_parser::{Item, Member, Modifier, TypeDecl};
use newbf_parser::names::{Build, Names, set_build, set_names};
use newbf_parser::parse_file;
use newbf_sema::SourceFile;

/// The `Test` class upstream's tests call, reduced to what they use: a failed
/// assertion (or `FatalError`) counts against the running test.
const SHIM: &str = r#"
namespace System {
	static class Test {
		public static int32 sFails;
		public static void Assert(bool b) { if (!b) { sFails = sFails + 1; } }
		public static void Assert(bool b, String msg) { if (!b) { sFails = sFails + 1; } }
		public static void FatalError(String msg) { sFails = sFails + 1; }
		public static void FatalError() { sFails = sFails + 1; }
		public static int32 TakeFails() { int32 f = sFails; sFails = 0; return f; }
	}
}
"#;

const CHILD_TIMEOUT: Duration = Duration::from_secs(60);

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() >= 3 && args[1] == "--one" {
        let skip = args
            .iter()
            .position(|a| a == "--skip")
            .and_then(|i| args.get(i + 1))
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        child(Path::new(&args[2]), skip);
        return;
    }
    let dir = args
        .get(1)
        .cloned()
        .or_else(|| std::env::var("NEWBF_UPSTREAM").ok())
        .expect("usage: upstream_tests <upstream IDEHelper/Tests/src> [out.md]");
    let out = args.get(2).cloned();
    parent(Path::new(&dir), out.as_deref());
}

/// Per-file result.
struct Row {
    file: String,
    compiled: bool,
    passed: usize,
    total: usize,
    note: String,
}

fn parent(dir: &Path, out: Option<&str>) {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("read {}: {e}", dir.display()))
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|x| x.to_str()) == Some("bf"))
        .collect();
    files.sort();
    if let Some(root) = dir.parent()
        && root.join("TestsB/src").is_dir()
    {
        files.push(root.join("TestsB"));
    }
    let exe = std::env::current_exe().expect("current exe");
    let mut rows = Vec::new();
    for f in &files {
        let row = run_file(&exe, f);
        eprintln!(
            "{:<28} {:<4} {:>3}/{:<3} {}",
            row.file,
            if row.compiled { "yes" } else { "no" },
            row.passed,
            row.total,
            row.note
        );
        rows.push(row);
    }
    let table = render(&rows);
    match out {
        Some(p) => std::fs::write(p, table).unwrap_or_else(|e| panic!("write {p}: {e}")),
        None => print!("{table}"),
    }
}

fn run_file(exe: &Path, f: &Path) -> Row {
    let name = f.file_name().unwrap().to_string_lossy().into_owned();
    let mut row = Row { file: name, compiled: false, passed: 0, total: 0, note: String::new() };
    let mut skip = 0usize;
    let mut crashes: Vec<String> = Vec::new();
    loop {
        let (lines, ok) = spawn(exe, f, skip);
        let mut ran = 0usize;
        for l in &lines {
            if let Some(d) = l.strip_prefix("DIAG ") {
                row.note = d.to_string();
            } else if let Some(n) = l.strip_prefix("TOTAL ") {
                row.compiled = true;
                row.total = n.parse().unwrap_or(0);
            } else if l.starts_with("PASS ") {
                row.passed += 1;
                ran += 1;
            } else if l.starts_with("FAIL ") {
                ran += 1;
            } else if let Some(n) = l.strip_prefix("RUN ") {
                crashes.push(n.to_string());
            }
        }
        // A `RUN name` with no PASS/FAIL after it is the test that crashed.
        let started = lines.iter().filter(|l| l.starts_with("RUN ")).count();
        crashes.truncate(crashes.len() - started);
        if ok || !row.compiled {
            if !ok && row.note.is_empty() {
                row.note = "the compiler crashed or timed out".into();
            }
            break;
        }
        if started > ran {
            let last = lines.iter().rev().find_map(|l| l.strip_prefix("RUN ")).unwrap_or("?");
            crashes.push(last.to_string());
        }
        skip += ran + 1;
        if skip >= row.total {
            break;
        }
    }
    if row.compiled && !crashes.is_empty() {
        row.note = format!("crashed or hung: {}", crashes.join(", "));
    }
    row
}

/// Run the child; its stdout lines and whether it exited cleanly.
fn spawn(exe: &Path, f: &Path, skip: usize) -> (Vec<String>, bool) {
    let mut child = Command::new(exe)
        .arg("--one")
        .arg(f)
        .arg("--skip")
        .arg(skip.to_string())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn child");
    let mut stdout = child.stdout.take().unwrap();
    let reader = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = stdout.read_to_string(&mut s);
        s
    });
    let start = Instant::now();
    let status = loop {
        if let Some(st) = child.try_wait().expect("wait child") {
            break Some(st);
        }
        if start.elapsed() > CHILD_TIMEOUT {
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let text = reader.join().unwrap_or_default();
    let lines = text.lines().map(str::to_string).collect();
    (lines, status.is_some_and(|s| s.success()))
}

fn render(rows: &[Row]) -> String {
    let files = rows.len();
    let compiled = rows.iter().filter(|r| r.compiled).count();
    let passed: usize = rows.iter().map(|r| r.passed).sum();
    let total: usize = rows.iter().map(|r| r.total).sum();
    let mut s = String::new();
    s.push_str(&format!(
        "**Totals: {compiled}/{files} files compiled; {passed}/{total} `[Test]` methods passed** \
         (the total counts only files that compiled).\n\n"
    ));
    s.push_str("| file | compiled? | passed / total | first diagnostic |\n|---|---|---|---|\n");
    for r in rows {
        let note = r.note.replace('|', "\\|").replace('`', "'");
        let note: String = note.chars().take(160).collect();
        s.push_str(&format!(
            "| {} | {} | {} / {} | {} |\n",
            r.file,
            if r.compiled { "yes" } else { "no" },
            r.passed,
            r.total,
            note
        ));
    }
    s
}

/// The `[Test]` methods of a file: (candidate symbols, display name).
fn find_tests(items: &[Item], src: &str, ns: &str, out: &mut Vec<(Vec<String>, String)>) {
    fn walk(td: &TypeDecl, src: &str, ns: &str, outer: &str, out: &mut Vec<(Vec<String>, String)>) {
        let tname = td.name.text(src);
        let path = if outer.is_empty() { tname.to_string() } else { format!("{outer}.{tname}") };
        for m in &td.members {
            match m {
                Member::Method { attributes, modifiers, name, params, generic_params, .. } => {
                    let is_test = attributes.iter().any(|a| {
                        let t = a.span.text(src).trim();
                        t == "Test" || t.starts_with("Test(") || t.starts_with("Test ")
                    });
                    let is_static = modifiers.iter().any(|(m, _)| matches!(m, Modifier::Static));
                    if is_test && is_static && params.is_empty() && generic_params.is_empty() {
                        let m = name.text(src);
                        let mut cands = vec![format!("{path}.{m}")];
                        if !ns.is_empty() {
                            cands.push(format!("{ns}.{path}.{m}"));
                        }
                        out.push((cands, format!("{path}.{m}")));
                    }
                }
                Member::Nested(n) => walk(n, src, ns, &path, out),
                _ => {}
            }
        }
    }
    for item in items {
        match item {
            Item::Namespace { body: Some(body), path, .. } => {
                let p = path.span().text(src).to_string();
                let full = if ns.is_empty() { p } else { format!("{ns}.{p}") };
                find_tests(body, src, &full, out);
            }
            Item::Type(td) => walk(td, src, ns, "", out),
            _ => {}
        }
    }
}

/// The `.bf` files under `dir`, in order.
fn bf_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut all: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
    all.sort();
    for p in all {
        if p.is_dir() {
            bf_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "bf") {
            out.push(p);
        }
    }
}

/// The projects that the one in `dir` names as dependencies.
fn named(dir: &Path, root: &Path) -> Vec<PathBuf> {
    let toml = std::fs::read_to_string(dir.join("BeefProj.toml")).unwrap_or_default();
    let Some(line) = toml.lines().find_map(|l| l.trim().strip_prefix("Dependencies")) else { return Vec::new() };
    let names = line.trim_start_matches([' ', '=', '{']).split(',').filter_map(|d| d.split('=').next());
    names.map(|n| root.join(n.trim())).filter(|dep| dep != dir && dep.join("src").is_dir()).collect()
}

/// The projects the one in `dir` depends on, each before what needs it.
fn dependencies(dir: &Path, root: &Path, out: &mut Vec<PathBuf>) {
    for dep in named(dir, root) {
        if !out.contains(&dep) {
            dependencies(&dep, root, out);
            out.push(dep);
        }
    }
}

fn child(path: &Path, skip: usize) {
    newbf_llvm::install_crash_handler();
    newbf_llvm::set_guard_mode(GuardMode::Thunk);
    let say = |s: String| {
        use std::io::Write;
        println!("{s}");
        let _ = std::io::stdout().flush();
    };
    // The projects it needs, the file (or the project's files), the shim.
    let mut paths = Vec::new();
    let (project, root) = if path.is_dir() {
        bf_files(&path.join("src"), &mut paths);
        (path.to_path_buf(), path.parent().map(Path::to_path_buf))
    } else {
        paths.push(path.to_path_buf());
        let p = path.parent().and_then(Path::parent).unwrap_or(Path::new("")).to_path_buf();
        (p.clone(), Some(p))
    };
    // N45: upstream compiles the files of its project together, and this one
    // uses a class of another. (Only its own tests are counted.)
    let mut own = std::mem::take(&mut paths);
    let tested = own.len();
    if path.ends_with("AppendDebugInfo.bf") {
        own.push(path.with_file_name("CustomObjectAlloc.bf"));
    }
    let mut deps = Vec::new();
    let root = root.unwrap_or_default();
    dependencies(&project, &root, &mut deps);
    // N42: which project each file is in. The corlib is 0; the one that is
    // tested comes last, and the shim, which all of them may use, is in 0.
    let mut of = Vec::new();
    for (i, d) in deps.iter().enumerate() {
        bf_files(&d.join("src"), &mut paths);
        of.resize(paths.len(), i as u16 + 1);
    }
    let last = deps.len() as u16 + 1;
    let at = |d: &PathBuf| deps.iter().position(|x| x == d).map(|i| i as u16 + 1);
    let mut needs = vec![Vec::new()];
    needs.extend(deps.iter().map(|d| named(d, &root).iter().filter_map(at).collect()));
    needs.push((1..last).collect());
    of.resize(paths.len() + own.len(), last);
    of.push(0);
    newbf_sema::set_projects(&of.iter().enumerate().map(|(i, p)| (FileId(i as u32), *p)).collect::<Vec<_>>(), &needs);
    // N49: and with the names of its project in a build of tests, as upstream
    // runs the suite (the shim has those of the build).
    let build = Build { config: "Test".into(), ..Build::default() };
    set_build(build);
    let mut known: HashMap<PathBuf, Names> = HashMap::new();
    if let Ok(Some(w)) = newbf_sema::Workspace::of(&project) {
        known.extend(w.files.iter().zip(&w.of).filter_map(|(f, p)| Some((f.canonicalize().ok()?, w.names.get(*p as usize)?.clone()))));
    }
    let named = |(i, p): (usize, &PathBuf)| Some((FileId(i as u32), known.get(&p.canonicalize().ok()?)?.clone()));
    set_names(None, paths.iter().chain(&own).enumerate().filter_map(named));
    let own_at = paths.len()..paths.len() + tested;
    paths.extend(own);
    let mut texts: Vec<(String, String)> = Vec::new();
    for p in &paths {
        let name = p.file_name().unwrap().to_string_lossy().into_owned();
        texts.push((name, std::fs::read_to_string(p).expect("read test file")));
    }
    texts.push(("TestShim.bf".into(), SHIM.into()));
    let mut units = Vec::new();
    for (i, (name, src)) in texts.iter().enumerate() {
        let (unit, pdiags) = parse_file(src, FileId(i as u32));
        if let Some(d) = pdiags.first() {
            let line = src[..d.span.lo as usize].matches('\n').count() + 1;
            say(format!("DIAG {name}:{line}: parse error: {}", d.message));
            return;
        }
        units.push(unit);
    }
    let files: Vec<SourceFile> = texts
        .iter()
        .zip(&units)
        .enumerate()
        .map(|(i, ((name, src), unit))| SourceFile { file: FileId(i as u32), src, unit, name })
        .collect();
    let program = newbf_sema::analyze(&files);
    if let Some(d) = program.diagnostics.first() {
        let (name, src) = texts.get(d.span.file.0 as usize).cloned().unwrap_or_default();
        let line = src.get(..d.span.lo as usize).map_or(0, |p| p.matches('\n').count() + 1);
        say(format!("DIAG {name}:{line}: {}", d.message));
        return;
    }
    let (mut module, emit) = match newbf_comptime::run_emission(&files) {
        Ok(r) => r,
        Err(e) => {
            say(format!("DIAG comptime emission failed: {e}"));
            return;
        }
    };
    // `--one FILE --all`: every diagnostic, for work on one file.
    if std::env::args().any(|a| a == "--all") {
        emit.diagnostics.iter().for_each(|d| eprintln!("{d}"));
    }
    if let Some(d) = emit.diagnostics.first() {
        say(format!("DIAG {d}"));
        return;
    }
    if let Err(e) = newbf_comptime::fold_comptime(&mut module) {
        say(format!("DIAG comptime evaluation failed: {e}"));
        return;
    }
    if let Err(e) = newbf_llvm::verify_module(&module) {
        say(format!("DIAG LLVM verify: {}", e.lines().next().unwrap_or("")));
        return;
    }
    let jit = match OrcJit::from_ir(&module) {
        Ok(j) => j,
        Err(e) => {
            say(format!("DIAG JIT: {}", format!("{e:?}").lines().next().unwrap_or("")));
            return;
        }
    };
    // N33: a program's static initializers are called from its `Main`; the
    // tests have none, so run them here first, in their order.
    let mut inits: Vec<(String, String)> = module
        .funcs
        .iter()
        .filter(|f| !f.is_extern)
        .filter_map(|f| {
            let i = f.name.rfind(".__newbf_sinit_")?;
            Some((f.name[i..].to_string(), f.name.clone()))
        })
        .collect();
    inits.sort();
    for (_, n) in &inits {
        if let Some(a) = jit.lookup(n) {
            // SAFETY: a synthesized static initializer is `static void()`.
            let f: extern "C" fn() = unsafe { std::mem::transmute::<usize, extern "C" fn()>(a as usize) };
            f();
        }
    }
    let mut tests = Vec::new();
    for f in &files[own_at] {
        find_tests(&f.unit.items, f.src, "", &mut tests);
    }
    say(format!("TOTAL {}", tests.len()));
    let take: extern "C" fn() -> i32 = match jit.lookup("System.Test.TakeFails").or_else(|| jit.lookup("Test.TakeFails")) {
        // SAFETY: the shim's `static int32 TakeFails()` — a nullary `i32` fn.
        Some(a) => unsafe { std::mem::transmute::<usize, extern "C" fn() -> i32>(a as usize) },
        None => {
            say("DIAG JIT link failed (an unresolved symbol, with no diagnostic)".into());
            return;
        }
    };
    for (cands, disp) in tests.iter().skip(skip) {
        let Some(addr) = cands.iter().find_map(|c| jit.lookup(c)) else {
            say(format!("FAIL {disp} (not emitted)"));
            continue;
        };
        say(format!("RUN {disp}"));
        // SAFETY: a `[Test]` method is `static void M()`.
        let f: extern "C" fn() = unsafe { std::mem::transmute::<usize, extern "C" fn()>(addr as usize) };
        take();
        f();
        if take() == 0 {
            say(format!("PASS {disp}"));
        } else {
            say(format!("FAIL {disp}"));
        }
    }
}
