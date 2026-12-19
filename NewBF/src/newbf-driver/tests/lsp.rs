//! N48: the language server as an editor meets it: the real program, a text
//! with `|` where the caret is, a question, and the answer.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use newbf_lsp::json::{Json, map};

const URI: &str = "file:///nowhere/a.bf";

struct Client {
    child: Child,
    to: Option<ChildStdin>,
    from: Receiver<Json>,
    id: u32,
    notes: Vec<Json>,
    dir: PathBuf,
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn position(src: &str, at: usize) -> Json {
    let from = src[..at].rfind('\n').map_or(0, |i| i + 1);
    map([("line", src[..at].matches('\n').count().into()), ("character", src[from..at].encode_utf16().count().into())])
}

/// The text without its `|`, and the place of that.
fn caret(marked: &str) -> (String, Json) {
    let at = marked.find('|').expect("no `|`");
    let src = marked.replacen('|', "", 1);
    let p = position(&src, at);
    (src, p)
}

fn doc(uri: &str) -> Json {
    map([("uri", uri.into())])
}

impl Client {
    /// A server in which nothing was said, and a folder of its own.
    fn raw() -> Client {
        Client::raw_as(&["lsp"])
    }

    fn raw_as(args: &[&str]) -> Client {
        static N: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("newbf-lsp-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(&dir).unwrap();
        let mut child = Command::new(env!("CARGO_BIN_EXE_newbf-driver"))
            .args(args)
            .env("XDG_CACHE_HOME", dir.join("cache"))
            .env_remove("NEWBF_CORLIB_DIR")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut out = BufReader::new(child.stdout.take().unwrap());
        let (tx, from) = channel();
        std::thread::spawn(move || {
            loop {
                let mut n = 0;
                loop {
                    let mut line = String::new();
                    if out.read_line(&mut line).unwrap_or(0) == 0 {
                        return;
                    }
                    if line.trim().is_empty() {
                        break;
                    }
                    if let Some(v) = line.strip_prefix("Content-Length: ") {
                        n = v.trim().parse().unwrap();
                    }
                }
                let mut b = vec![0; n];
                if out.read_exact(&mut b).is_err() {
                    return;
                }
                let j = Json::read(std::str::from_utf8(&b).unwrap()).unwrap();
                if tx.send(j).is_err() {
                    return;
                }
            }
        });
        let to = child.stdin.take();
        Client { child, to, from, id: 0, notes: Vec::new(), dir }
    }

    fn new() -> Client {
        let mut c = Client::raw();
        let can = r#"{"textDocument":{"hover":{"contentFormat":["markdown"]},"documentSymbol":{"hierarchicalDocumentSymbolSupport":true}}}"#;
        c.ask("initialize", map([("capabilities", Json::read(can).unwrap())])).unwrap();
        c.tell("initialized", map([]));
        c
    }

    /// A server that has `src` open.
    fn with(src: &str) -> Client {
        let mut c = Client::new();
        c.open(URI, src);
        c
    }

    fn write(&mut self, j: &Json) {
        let t = j.to_string();
        write!(self.to.as_mut().unwrap(), "Content-Length: {}\r\n\r\n{t}", t.len()).unwrap();
    }

    fn send(&mut self, method: &str, params: Json) -> u32 {
        self.id += 1;
        self.write(&map([("jsonrpc", "2.0".into()), ("id", self.id.into()), ("method", method.into()), ("params", params)]));
        self.id
    }

    fn tell(&mut self, method: &str, params: Json) {
        self.write(&map([("jsonrpc", "2.0".into()), ("method", method.into()), ("params", params)]));
    }

    fn next(&mut self) -> Json {
        self.from.recv_timeout(Duration::from_secs(60)).expect("no answer")
    }

    fn answer(&mut self, id: u32) -> Result<Json, (i32, String)> {
        loop {
            let j = self.next();
            if j.at("id").num() == Some(id) {
                return match j.at("error") {
                    Json::Null => Ok(j.at("result").clone()),
                    e => {
                        let Json::Num(n) = e.at("code") else { panic!("no code") };
                        Err((*n as i32, e.at("message").str().unwrap().to_string()))
                    }
                };
            }
            self.notes.push(j);
        }
    }

    fn ask(&mut self, method: &str, params: Json) -> Result<Json, (i32, String)> {
        let id = self.send(method, params);
        self.answer(id)
    }

    fn at(&mut self, method: &str, place: Json) -> Result<Json, (i32, String)> {
        self.ask(&format!("textDocument/{method}"), map([("textDocument", doc(URI)), ("position", place)]))
    }

    fn open(&mut self, uri: &str, src: &str) {
        let d = map([("uri", uri.into()), ("languageId", "beef".into()), ("version", 1u32.into()), ("text", src.into())]);
        self.tell("textDocument/didOpen", map([("textDocument", d)]));
    }

    fn change(&mut self, uri: &str, version: u32, changes: Vec<Json>) {
        let d = map([("uri", uri.into()), ("version", version.into())]);
        self.tell("textDocument/didChange", map([("textDocument", d), ("contentChanges", changes.into())]));
    }

    fn whole(&mut self, uri: &str, version: u32, src: &str) {
        self.change(uri, version, vec![map([("text", src.into())])]);
    }

    /// The mistakes told of `uri` next, for which `wanted` is true.
    fn faults(&mut self, uri: &str, wanted: impl Fn(&[String], &Json) -> bool) -> Vec<String> {
        let until = Instant::now() + Duration::from_secs(60);
        loop {
            assert!(Instant::now() < until);
            let j = if self.notes.is_empty() { self.next() } else { self.notes.remove(0) };
            if j.at("method").str() != Some("textDocument/publishDiagnostics") || j.at("params").at("uri").str() != Some(uri) {
                continue;
            }
            let one = |d: &Json| {
                let (a, b) = (d.at("range").at("start"), d.at("range").at("end"));
                let n = |p: &Json, k: &str| p.at(k).num().unwrap();
                let kind = if d.at("severity").num() == Some(1) { "error" } else { "warning" };
                format!("{}:{}-{}:{} {kind}: {}", n(a, "line"), n(a, "character"), n(b, "line"), n(b, "character"), d.at("message").str().unwrap())
            };
            let all: Vec<String> = j.at("params").at("diagnostics").list().iter().map(one).collect();
            if wanted(&all, j.at("params").at("version")) {
                return all;
            }
        }
    }

    /// What is told of the text of this version first.
    fn faults_of(&mut self, version: u32) -> Vec<String> {
        self.faults(URI, |_, v| v.num() == Some(version))
    }

    fn file(&self, name: &str, text: &str) -> String {
        let p = self.dir.join(name);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, text).unwrap();
        uri(&p)
    }
}

fn uri(p: &Path) -> String {
    format!("file://{}", p.display())
}

/// A program with `body` in its `Main`.
fn main_of(decls: &str, body: &str) -> String {
    format!("using System;\nusing System.Collections;\n{decls}\nclass Program\n{{\n\tpublic static int32 Main()\n\t{{\n\t\t{body}\n\t\treturn 0;\n\t}}\n}}\n")
}

fn ask(method: &str, marked: &str) -> (String, Json) {
    let (src, place) = caret(marked);
    let mut c = Client::with(&src);
    let a = c.at(method, place).unwrap();
    (src, a)
}

/// The names that are offered, in their order.
fn offered(marked: &str) -> Vec<String> {
    labels(&ask("completion", marked).1)
}

fn labels(a: &Json) -> Vec<String> {
    a.at("items").list().iter().map(|i| i.at("label").str().unwrap().to_string()).collect()
}

#[track_caller]
fn offers(marked: &str, some: &[&str], none: &[&str]) {
    let all = offered(marked);
    for s in some {
        assert!(all.iter().any(|a| a == s), "`{s}` is not in {all:?}");
    }
    for s in none {
        assert!(!all.iter().any(|a| a == s), "`{s}` is in {all:?}");
    }
}

#[track_caller]
fn hovers(marked: &str, parts: &[&str]) {
    let (_, a) = ask("hover", marked);
    let text = a.at("contents").at("value").str().unwrap_or("nothing").to_string();
    for p in parts {
        assert!(text.contains(p), "`{p}` is not in: {text}");
    }
}

/// The line that a location is in, with the name in `[]`.
fn line_at(src: &str, range: &Json) -> String {
    let (a, b) = (range.at("start"), range.at("end"));
    let line = src.lines().nth(a.at("line").num().unwrap() as usize).unwrap();
    let units: Vec<u16> = line.encode_utf16().collect();
    let (x, y) = (a.at("character").num().unwrap() as usize, b.at("character").num().unwrap() as usize);
    let s = |u: &[u16]| String::from_utf16(u).unwrap();
    format!("{}[{}]{}", s(&units[..x]), s(&units[x..y]), s(&units[y..])).trim().to_string()
}

#[track_caller]
fn declared(marked: &str, line: &str) {
    let (src, a) = ask("definition", marked);
    assert_eq!(a.at("uri").str(), Some(URI), "{a}");
    assert_eq!(line_at(&src, a.at("range")), line);
}

// ── 1. documents ─────────────────────────────────────────────────────────

#[test]
fn what_it_can_is_told() {
    let mut c = Client::raw();
    let a = c.ask("initialize", map([])).unwrap();
    let can = a.at("capabilities");
    for k in ["hoverProvider", "definitionProvider", "referencesProvider", "documentHighlightProvider", "documentSymbolProvider", "workspaceSymbolProvider"] {
        assert!(can.at(k).is_true(), "{k}");
    }
    assert_eq!(can.at("textDocumentSync").at("change").num(), Some(2));
    assert_eq!(can.at("completionProvider").at("triggerCharacters").to_string(), "[\".\"]");
}

#[test]
fn nothing_before_initialize_and_nothing_after_shutdown() {
    let mut c = Client::raw();
    assert_eq!(c.at("hover", map([])).unwrap_err().0, -32002);
    c.ask("initialize", map([])).unwrap();
    assert_eq!(c.ask("shutdown", Json::Null), Ok(Json::Null));
    assert_eq!(c.at("hover", map([])).unwrap_err().0, -32600);
    c.tell("exit", Json::Null);
    assert_eq!(c.child.wait().unwrap().code(), Some(0));
}

#[test]
fn an_editor_that_is_gone_ends_it() {
    let mut c = Client::new();
    c.to = None;
    assert_eq!(c.child.wait().unwrap().code(), Some(1));
}

#[test]
fn what_it_does_not_know_is_refused() {
    let mut c = Client::new();
    assert_eq!(c.ask("textDocument/nothing", map([])).unwrap_err().0, -32601);
    c.tell("$/whatever", map([]));
    write!(c.to.as_mut().unwrap(), "Content-Length: 3\r\n\r\n{{a}}").unwrap();
    assert_eq!(c.next().at("error").at("code").to_string(), "-32700");
    write!(c.to.as_mut().unwrap(), "Content-Length: 400000\r\n\r\n{}", "[".repeat(400_000)).unwrap();
    assert_eq!(c.next().at("error").at("code").to_string(), "-32700");
    // It goes on.
    c.open(URI, &main_of("", "int a = b;"));
    assert!(c.faults(URI, |f, _| !f.is_empty())[0].contains("`b`"));
}

#[test]
fn a_question_about_nothing() {
    let mut c = Client::new();
    for m in ["hover", "definition", "references", "documentHighlight", "completion", "signatureHelp", "documentSymbol"] {
        let a = c.at(m, position("", 0)).unwrap();
        assert!(a.is_null() || a.list().is_empty(), "{m}: {a}");
        assert_eq!(c.ask(&format!("textDocument/{m}"), Json::Null), Ok(Json::Null), "{m}");
    }
    c.open(URI, "");
    for m in ["hover", "definition", "completion"] {
        assert!(c.at(m, map([("line", 7u32.into()), ("character", 99u32.into())])).is_ok());
    }
}

#[test]
fn a_question_that_is_cancelled() {
    let src = main_of("", "int aa = 1; a");
    let mut c = Client::with(&src);
    // (All in one piece: the server has them before it begins.)
    let mut text = String::new();
    for i in 0..20 {
        let q = map([("jsonrpc", "2.0".into()), ("id", (100 + i as u32).into()), ("method", "textDocument/references".into()), ("params", map([("textDocument", doc(URI)), ("position", position(&src, src.find("aa").unwrap()))]))]).to_string();
        text += &format!("Content-Length: {}\r\n\r\n{q}", q.len());
    }
    let q = map([("jsonrpc", "2.0".into()), ("method", "$/cancelRequest".into()), ("params", map([("id", 119u32.into())]))]).to_string();
    text += &format!("Content-Length: {}\r\n\r\n{q}", q.len());
    c.to.as_mut().unwrap().write_all(text.as_bytes()).unwrap();
    assert!(c.answer(100).is_ok());
    assert_eq!(c.answer(119).unwrap_err().0, -32800);
}

#[test]
fn a_change_of_a_range_after_what_has_two_units() {
    let src = "/* é😀 */ class A { int aé; }\r\nclass B\r\n{\r\n\tA mA;\r\n}\r\n";
    let mut c = Client::with(src);
    // `A mA;` becomes `Ax mA;`, and the first line's `A` the same.
    let edit = |line: u32, a: u32, b: u32, t: &str| map([("range", map([("start", map([("line", line.into()), ("character", a.into())])), ("end", map([("line", line.into()), ("character", b.into())]))])), ("text", t.into())]);
    c.change(URI, 2, vec![edit(3, 1, 2, "Ax"), edit(0, 16, 17, "Ax")]);
    assert_eq!(c.faults_of(2), Vec::<String>::new());
    let a = c.at("definition", map([("line", 3u32.into()), ("character", 2u32.into())])).unwrap();
    assert_eq!(a.at("range").to_string(), r#"{"start":{"line":0,"character":16},"end":{"line":0,"character":18}}"#);
}

#[test]
fn the_editors_text_is_before_the_discs() {
    let mut c = Client::new();
    c.file("P/BeefProj.toml", "FileVersion = 1\n");
    let a = c.file("P/src/A.bf", "class A { public static int One() => 1; }");
    let b = c.file("P/src/B.bf", "class B { int mX = A.Two(); }");
    c.open(&b, "class B { int mX = A.Two(); }");
    assert!(c.faults(&b, |f, _| !f.is_empty())[0].contains("Two"));
    c.open(&a, "class A { public static int Two() => 1; }");
    c.faults(&b, |f, _| f.is_empty());
    // Closed, the disc's is the one that counts.
    c.tell("textDocument/didClose", map([("textDocument", doc(&a))]));
    c.faults(&b, |f, _| !f.is_empty());
}

#[test]
fn a_folder_the_editor_names_is_one_program() {
    // As `newbf run FOLDER` takes it: every Beef file under it, with no BeefProj.toml.
    let mut c = Client::raw();
    let dir = std::fs::canonicalize(&c.dir).unwrap().join("!App");
    let opts = map([("programs", vec![Json::from(dir.display().to_string().as_str())].into())]);
    c.ask("initialize", map([("capabilities", map([])), ("initializationOptions", opts)])).unwrap();
    c.tell("initialized", map([]));
    c.file("!App/MainLayout,a8d", "class MainLayout { public virtual void Greet() {} }");
    let main = c.file("!App/Main,a8d", "class MainWindow : MainLayout { public override void Greet() {} }");
    c.open(&main, "class MainWindow : MainLayout { public override void Greet() {} }");
    c.faults(&main, |f, _| f.is_empty());
    // A folder not named: each file is a program of its own, as before.
    c.file("Other/MainLayout.bf", "class MainLayout { public virtual void Greet() {} }");
    let other = c.file("Other/Main.bf", "class MainWindow : MainLayout { public override void Greet() {} }");
    c.open(&other, "class MainWindow : MainLayout { public override void Greet() {} }");
    assert!(c.faults(&other, |f, _| !f.is_empty())[0].contains("MainLayout"));
}

#[test]
fn the_project_is_the_nearest_folder_above() {
    let mut c = Client::new();
    c.file("W/BeefSpace.toml", "Projects = {App = {Path = \"App\"}, Lib = {Path = \"Lib\"}}\n[Workspace]\nStartupProject = \"App\"\n");
    c.file("W/App/BeefProj.toml,fff", "Dependencies = {corlib = \"*\", Lib = \"*\"}\n");
    c.file("W/Lib/BeefProj.toml", "FileVersion = 1\n");
    let lib = c.file("W/Lib/src/Lib.bf,a8d", "namespace Lib; public class Tool { public static int Do() => 3; }");
    let src = "using Lib; class App { int mX = Tool.Do(); }";
    let app = c.file("W/App/src/App.bf", src);
    c.open(&app, src);
    assert_eq!(c.faults(&app, |_, _| true), Vec::<String>::new());
    let a = c.ask("textDocument/definition", map([("textDocument", doc(&app)), ("position", position(src, src.find("Do").unwrap()))])).unwrap();
    assert!(a.at("uri").str().unwrap().ends_with("Lib.bf%2Ca8d"), "{a}");
    // And the other way: who uses it is in the same workspace.
    let text = "namespace Lib; public class Tool { public static int Do() => 3; }";
    c.open(&lib, text);
    let a = c.ask("textDocument/references", map([("textDocument", doc(&lib)), ("position", position(text, text.find("Do").unwrap()))])).unwrap();
    assert_eq!(a.list().len(), 2, "{a}");
}

#[test]
fn a_file_that_is_not_on_the_disc_yet() {
    let mut c = Client::new();
    c.file("P/BeefProj.toml", "FileVersion = 1\n");
    let a = c.file("P/src/A.bf", "class A { int mX = New.Two(); }");
    c.open(&a, "class A { int mX = New.Two(); }");
    c.faults(&a, |f, _| !f.is_empty());
    let new = uri(&c.dir.join("P/src/New.bf"));
    c.open(&new, "class New { public static int Two() => 2; }");
    c.faults(&a, |f, _| f.is_empty());
    // (With RISC OS's type for its name's end, too.)
    c.change(&a, 2, vec![map([("text", "class A { int mX = New.Two() + Newer.Three(); }".into())])]);
    c.faults(&a, |f, _| !f.is_empty());
    let newer = uri(&c.dir.join("P/src/Newer,a8d"));
    c.open(&newer, "class Newer { public static int Three() => 3; }");
    c.faults(&a, |f, _| f.is_empty());
}

#[test]
fn a_project_that_is_not_there_is_told() {
    let mut c = Client::new();
    let toml = c.file("P/BeefProj.toml", "Dependencies = {Nowhere = \"*\"}\n");
    let a = c.file("P/src/A.bf", "class A { int mX = 1; }");
    c.open(&a, "class A { int mX = 1; }");
    assert!(c.faults(&toml, |f, _| !f.is_empty())[0].contains("Nowhere"));
}

// ── 2. errors ────────────────────────────────────────────────────────────

#[test]
fn a_mistake_is_over_its_word() {
    let src = main_of("", "String é = \"😀\"; int a = wrong; delete é;");
    let mut c = Client::with(&src);
    let at = src.lines().nth(7).unwrap();
    let from = at[..at.find("wrong").unwrap()].encode_utf16().count();
    assert_eq!(c.faults(URI, |f, _| !f.is_empty())[0].split(' ').next().unwrap(), format!("7:{from}-7:{}", from + 5));
}

#[test]
fn a_mistake_that_is_gone_is_taken_back() {
    let mut c = Client::with(&main_of("", "int a = wrong;"));
    assert_eq!(c.faults(URI, |f, _| !f.is_empty()).len(), 1);
    c.whole(URI, 2, &main_of("", "int a = 1; a++;"));
    assert_eq!(c.faults_of(2), Vec::<String>::new());
}

#[test]
fn closing_takes_back() {
    let mut c = Client::with(&main_of("", "int a = wrong;"));
    assert_eq!(c.faults(URI, |f, _| !f.is_empty()).len(), 1);
    c.tell("textDocument/didClose", map([("textDocument", doc(URI))]));
    c.faults(URI, |f, v| f.is_empty() && v.is_null());
}

#[test]
fn warnings_and_memory() {
    let src = main_of("class Foo { }", "let f = new Foo(); delete f; delete f;\n\t\tlet g = new Foo();\n\t\t#warning careful");
    let mut c = Client::with(&src);
    let all = c.faults_of(1);
    assert!(all.iter().any(|f| f.contains("warning") && f.contains("7:") && f.contains('f')), "{all:?}");
    assert!(all.iter().any(|f| f.starts_with("8:") && f.contains("warning")), "{all:?}");
}

#[test]
fn half_a_statement_is_one_mistake() {
    let mut c = Client::with(&main_of("", "String s = \"\";\n\t\ts.\n\t\tint b = 3;"));
    let all = c.faults_of(1);
    assert!(all.iter().all(|f| f.starts_with("8:") || f.starts_with("9:")), "{all:?}");
    assert!(all.len() <= 2, "{all:?}");
}

#[test]
fn a_comptime_method_without_an_end() {
    let decls = "class G { public const int cA = 3; [OnCompile(.TypeInit), Comptime] static void Never() { int a = 0; while (true) { a++; } } }";
    let src = main_of(decls, "int a = G.cA;");
    let mut c = Client::with(&src);
    // Questions are answered all the while.
    let at = position(&src, src.find("cA;").unwrap());
    let t = Instant::now();
    assert!(c.at("hover", at).unwrap().to_string().contains("cA"));
    assert!(t.elapsed() < Duration::from_secs(5));
    let all = c.faults(URI, |f, _| !f.is_empty());
    assert!(all[0].contains("Never"), "{all:?}");
}

#[test]
fn what_comptime_methods_write_is_no_mistake() {
    let decls = "class Gen { [OnCompile(.TypeInit), Comptime] static void Make() { Compiler.EmitTypeBody(typeof(Self), \"public static int Made() => 7;\"); } }";
    let src = main_of(decls, "int a = Gen.Made(); a++;");
    let mut c = Client::with(&src);
    let all = c.faults_of(1);
    assert_eq!(all, Vec::<String>::new());
    // While typing it runs no more, and what it wrote is still known.
    for v in 2..6 {
        c.whole(URI, v, &format!("{src}// {v}\n"));
        std::thread::sleep(Duration::from_millis(300));
    }
    assert_eq!(c.faults_of(5), Vec::<String>::new());
    c.whole(URI, 6, &src.replace("a++", "a = null"));
    let all = c.faults(URI, |f, v| v.num() == Some(6) && !f.is_empty());
    assert!(all.len() == 1 && all[0].contains("null"), "{all:?}");
}

#[test]
fn what_is_too_deep_is_told() {
    let mut c = Client::with(&main_of("", &format!("int a = {};", "(".repeat(200_000))));
    assert!(c.faults_of(1)[0].contains("too deep"));
    assert_eq!(c.at("completion", position("", 0)), Ok(Json::Null));
}

// ── 4. hover ─────────────────────────────────────────────────────────────

const SHOP: &str = "/// What is sold.\npublic class Item<T>\n{\n\t/// How many\n\t/// there are.\n\tpublic T mCount;\n\t/** Take `n` away. */\n\tpublic T Take(T n, bool all = false) { mCount = n; return n; }\n\tpublic int Price { get; set; }\n\tprivate int mSecret;\n\tprotected int mKept;\n\tpublic static Item<T> Make() => new Item<T>();\n}\nenum Shape { case Round(float r); case Flat; }\nenum Plain { One, Two }\n";

#[test]
fn hover_on_a_field_of_a_generic_type() {
    hovers(&main_of(SHOP, "let i = scope Item<int32>(); i.m|Count = 3;"), &["public int32 mCount", "Item", "How many", "there are."]);
}

#[test]
fn hover_on_a_method() {
    hovers(&main_of(SHOP, "let i = scope Item<int32>(); i.T|ake(3);"), &["int32 Take(int32 n, bool all = false)", "Take `n` away."]);
}

#[test]
fn hover_on_a_type_and_a_local() {
    hovers(&main_of(SHOP, "It|em<int> i = null;"), &["class Item<", "What is sold."]);
    hovers(&main_of(SHOP, "var lo|cal = scope List<String>();"), &["List<String> local"]);
    hovers(&main_of(SHOP, "v|ar local = 3.0f; local++;"), &["float"]);
}

#[test]
fn hover_on_the_corlibs() {
    hovers(&main_of("", "String s = scope .(); s.App|end(\"a\");"), &["Append("]);
    hovers(&main_of("", "Cons|ole.WriteLine();"), &["class Console"]);
    hovers(&main_of("", "in|t32 a = 0;"), &["int32"]);
}

#[test]
fn hover_on_a_case_and_a_property() {
    hovers(&main_of(SHOP, "Shape s = .Rou|nd(1);"), &["Round(float r)"]);
    hovers(&main_of(SHOP, "Plain p = .T|wo;"), &["Two", "1"]);
    hovers(&main_of(SHOP, "let i = scope Item<int>(); i.Pr|ice = 1;"), &["int Price"]);
}

#[test]
fn hover_on_nothing() {
    for s in ["// a wo|rd", "String s = \"a wo|rd\";", "int a = 1|2;", " | "] {
        assert_eq!(ask("hover", &main_of("", s)).1, Json::Null, "{s}");
    }
}

// ── 5. definition, references, highlights ────────────────────────────────

#[test]
fn definition_of_each_kind() {
    declared(&main_of(SHOP, "let i = scope Item<int>(); i.Ta|ke(3);"), "public T [Take](T n, bool all = false) { mCount = n; return n; }");
    declared(&main_of(SHOP, "let i = scope Item<int>(); i.mCo|unt = 3;"), "public T [mCount];");
    declared(&main_of(SHOP, "let i = scope It|em<int>();"), "public class [Item]<T>");
    declared(&main_of(SHOP, "Shape s = .Fl|at;"), "enum Shape { case Round(float r); case [Flat]; }");
}

#[test]
fn definition_of_locals() {
    declared(&main_of(SHOP, "int a = 1; { int b = a; b = |a; }"), "int [a] = 1; { int b = a; b = a; }");
    declared(&main_of(SHOP, "for (int i < 3) { i|.ToString(.. scope .()); }"), "for (int [i] < 3) { i.ToString(.. scope .()); }");
    declared(&main_of(SHOP, "Shape s = .Flat; if (s case .Round(let r)) { float q = |r; }"), "Shape s = .Flat; if (s case .Round(let [r])) { float q = r; }");
    declared(&main_of(SHOP, "delegate int(int) f = scope (x) => x| + 1;"), "delegate int(int) f = scope ([x]) => x + 1;");
}

#[test]
fn definition_from_the_end_of_a_name() {
    declared(&main_of("", "int abc = 1; abc|++;"), "int [abc] = 1; abc++;");
    declared(&main_of("", "int é😀 = 1; int x = é😀|;").replace("é😀", "éa"), "int [éa] = 1; int x = éa;");
}

#[test]
fn definition_in_the_corlib_is_a_file() {
    let (src, place) = caret(&main_of("", "let l = scope List<int>(); l.Ad|d(3);"));
    let mut c = Client::with(&src);
    assert!(!c.dir.join("cache").exists());
    let a = c.at("definition", place).unwrap();
    let at = a.at("uri").str().unwrap().to_string();
    let path = PathBuf::from(at.strip_prefix("file://").unwrap());
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(line_at(&text, a.at("range")).contains("[Add](T v)"), "{}", line_at(&text, a.at("range")));
    assert!(std::fs::metadata(&path).unwrap().permissions().readonly());
    // Only the one that was asked for.
    assert_eq!(std::fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
    // In it there are answers too, and nobody is told of mistakes.
    c.open(&at, &text);
    let t = text.find("mCap").unwrap();
    let there = map([("textDocument", doc(&at)), ("position", position(&text, t + 1))]);
    assert!(c.ask("textDocument/hover", there.clone()).unwrap().to_string().contains("mCap"));
    assert_eq!(c.ask("textDocument/definition", there.clone()).unwrap().at("uri").str(), Some(at.as_str()));
    assert!(!c.ask("textDocument/documentSymbol", there.clone()).unwrap().list().is_empty());
    assert!(c.ask("textDocument/prepareRename", there).unwrap_err().1.contains("corlib"));
    assert!(c.notes.iter().all(|n| n.at("params").at("uri").str() != Some(&at)));
}

#[test]
fn references_with_the_declaration_and_without() {
    let (src, place) = caret(&main_of("class A { public int mX; public int Two() => mX * 2; }", "let a = scope A(); a.mX| = 3; int b = a.mX;"));
    let mut c = Client::with(&src);
    let q = |with: bool| map([("textDocument", doc(URI)), ("position", place.clone()), ("context", map([("includeDeclaration", with.into())]))]);
    assert_eq!(c.ask("textDocument/references", q(true)).unwrap().list().len(), 4);
    assert_eq!(c.ask("textDocument/references", q(false)).unwrap().list().len(), 3);
}

#[test]
fn references_of_one_of_two_with_the_same_name() {
    let (src, a) = ask("references", &main_of("class A { public int mX; }\nclass B { public int mX; }", "scope A().mX| = 3; scope B().mX = 4; int mX = 1; mX++;"));
    let lines: Vec<String> = a.list().iter().map(|l| line_at(&src, l.at("range"))).collect();
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(lines[0], "class A { public int [mX]; }");
}

#[test]
fn references_of_an_override_are_the_familys() {
    let decls = "class A { public virtual void Go() { } }\nclass B : A { public override void Go() { base.Go(); } }\nclass C { public void Go() { } }";
    let (src, a) = ask("references", &main_of(decls, "A a = scope B(); a.Go|(); scope C().Go();"));
    let lines: Vec<String> = a.list().iter().map(|l| line_at(&src, l.at("range"))).collect();
    assert_eq!(lines.len(), 4, "{lines:?}");
}

#[test]
fn highlights_say_which_are_written() {
    let (_, a) = ask("documentHighlight", &main_of("", "int a|b = 1; ab += 2; int c = ab; ab++; if (ab == 3) { }"));
    let kinds: Vec<u32> = a.list().iter().map(|h| h.at("kind").num().unwrap()).collect();
    assert_eq!(kinds, [3, 3, 2, 3, 2]);
}

// ── 6. completion ────────────────────────────────────────────────────────

#[test]
fn members_after_a_dot() {
    offers(&main_of(SHOP, "let i = scope Item<int>(); i.|"), &["mCount", "Take", "Price", "ToString", "GetType"], &["mSecret", "mKept", "Make", "this", "i"]);
}

#[test]
fn static_members_after_a_type() {
    offers(&main_of(SHOP, "Item<int>.|"), &["Make"], &["mCount", "Take"]);
    offers(&main_of(SHOP, "Math.|"), &["Max", "Min"], &[]);
}

#[test]
fn members_of_the_base_and_of_an_extension() {
    let decls = "class A { public int mA; protected int mB; private int mC; }\nclass B : A { public int mD; void F() { this.| } }\nextension A { public void More() { } }";
    offers(&main_of(decls, ""), &["mA", "mB", "mD", "More", "F"], &["mC"]);
}

#[test]
fn a_private_member_of_its_own_type() {
    let decls = "class A { private int mC; static void F(A a) { a.| } }";
    offers(&main_of(decls, ""), &["mC"], &["F"]);
}

#[test]
fn a_statement_follows() {
    offers(&main_of(SHOP, "String s = scope .();\n\t\ts.|\n\t\tint b = 3; b++;"), &["Append", "Length", "Clear"], &["b"]);
    offers(&main_of(SHOP, "String s = scope .();\n\t\ts.|\n\t\ts.Clear();"), &["Append"], &[]);
    offers(&main_of(SHOP, "String s = scope .();\n\t\tif (s.|\n\t\ts.Clear();"), &["IsEmpty"], &[]);
}

#[test]
fn in_an_argument_and_in_an_open_call() {
    offers(&main_of(SHOP, "let i = scope Item<int>(); Math.Max(1, i.|);"), &["mCount"], &[]);
    offers(&main_of(SHOP, "let i = scope Item<int>(); Math.Max(1, i.|\n\t\tint c = 1;"), &["mCount"], &[]);
    offers(&main_of(SHOP, "let l = scope List<Item<int>>(); l.Add(l[0].|"), &["mCount"], &[]);
}

#[test]
fn in_a_string_with_holes() {
    offers(&main_of(SHOP, "let i = scope Item<int>(); let s = scope $\"a {i.|} b\";"), &["mCount"], &[]);
    offers(&main_of(SHOP, "let i = scope Item<int>(); let s = scope $\"a {i.|\";"), &["mCount"], &[]);
    assert_eq!(ask("completion", &main_of(SHOP, "let s = scope $\"a i.| b\";")).1, Json::Null);
}

#[test]
fn cases_after_a_lone_dot() {
    offers(&main_of(SHOP, "Shape s = .|"), &["Round", "Flat"], &["One", "s"]);
    offers(&main_of(SHOP, "Plain p = .One; if (p == .|) { }"), &["One", "Two"], &["Round"]);
    offers(&main_of("class A { public static A Make() => null; public static int Not() => 1; public static A sOne; }", "A a = .|"), &["Make", "sOne"], &["Not"]);
}

#[test]
fn cases_in_a_switch() {
    offers(&main_of(SHOP, "Shape s = .Flat;\n\t\tswitch (s)\n\t\t{\n\t\tcase .|\n\t\t}"), &["Round", "Flat"], &["One"]);
    offers(&main_of(SHOP, "Plain s = .One;\n\t\tswitch (s)\n\t\t{\n\t\tcase .One: s = .Two;\n\t\tcase .T|:\n\t\t}"), &["Two"], &["Round"]);
}

#[test]
fn names_in_a_method() {
    let decls = "class Store { int mItems; static int sAll; void Go(int param) { int local = 1; | } void Later() { } }";
    offers(&main_of(decls, ""), &["mItems", "sAll", "param", "local", "Go", "Later", "Store"], &[]);
    for (word, name) in [("Str", "String"), ("Sys", "System"), ("ret", "return"), ("th", "this"), ("ne", "new")] {
        offers(&main_of(&decls.replace('|', &format!("{word}|")), ""), &[name], &[]);
    }
}

#[test]
fn what_is_nearest_is_first() {
    let decls = "class Store { int mCount; void Counted() { int count = 1; cou| } }";
    assert_eq!(offered(&main_of(decls, ""))[..3], ["count", "Counted", "mCount"]);
}

#[test]
fn a_local_is_not_there_before_it_is_declared_nor_after_its_block() {
    offers(&main_of("", "{ int early = 1; } lat|\n\t\tint later = 1;"), &[], &["later"]);
    offers(&main_of("", "{ int early = 1; } ear|\n\t\tint later = 1;"), &[], &["early"]);
}

#[test]
fn by_parts_of_a_name() {
    let decls = "class Files { public static void GetFileName() { } public static void GatherNoFun() { } public static void Other() { } }";
    let all = offered(&main_of(decls, "Files.gfn|"));
    assert_eq!(all[0], "GetFileName");
    assert!(!all.contains(&"Other".to_string()));
}

#[test]
fn types_where_a_type_is_wanted() {
    offers(&main_of(SHOP, "List<It|> l = null;"), &["Item"], &["if"]);
    offers(&main_of("namespace Deep.Down { class Inner { } }", "Deep.|"), &["Down"], &["Inner"]);
    offers(&main_of("namespace Deep.Down { class Inner { } }", "Deep.Down.| a = null;"), &["Inner"], &[]);
    offers("using Sys|;", &["System"], &[]);
}

#[test]
fn a_name_in_a_type_and_after_new() {
    offers(&main_of("class A { Str| mName; }", ""), &["String", "StringView"], &[]);
    offers(&main_of(SHOP, "let i = new It|"), &["Item"], &["return"]);
    offers(&main_of("class A { pub| }", ""), &["public"], &["return"]);
}

#[test]
fn nothing_where_a_new_name_is_written() {
    assert_eq!(ask("completion", &main_of("", "int na| = 3;")).1, Json::Null);
    assert_eq!(ask("completion", &main_of("", "// com|")).1, Json::Null);
    assert_eq!(ask("completion", &main_of("", "int a = 12|;")).1, Json::Null);
}

#[test]
fn an_item_has_its_text_and_its_comment() {
    let (src, place) = caret(&main_of(SHOP, "let i = scope Item<int>(); i.Ta|;"));
    let mut c = Client::with(&src);
    let a = c.at("completion", place).unwrap();
    let item = a.at("items").list().iter().find(|i| i.at("label").str() == Some("Take")).unwrap().clone();
    assert_eq!(item.at("kind").num(), Some(2));
    assert!(item.at("detail").str().unwrap().contains("Take(int n, bool all = false)"), "{item}");
    assert_eq!(line_at(&src, item.at("textEdit").at("range")), "let i = scope Item<int>(); i.[Ta];");
    assert!(item.at("documentation").is_null());
    let item = c.ask("completionItem/resolve", item).unwrap();
    assert!(item.at("documentation").at("value").str().unwrap().contains("away"), "{item}");
}

#[test]
fn all_of_a_word_is_replaced() {
    let (src, a) = ask("completion", &main_of(SHOP, "let i = scope Item<int>(); i.Ta|ky(3);"));
    let item = &a.at("items").list()[0];
    assert_eq!(line_at(&src, item.at("textEdit").at("range")), "let i = scope Item<int>(); i.[Taky](3);");
}

#[test]
fn two_hundred_at_most() {
    let many: String = (0..300).map(|i| format!("public int mField{i}; ")).collect();
    let (_, a) = ask("completion", &main_of(&format!("class Many {{ {many} }}"), "scope Many().|"));
    assert_eq!(a.at("items").list().len(), 200);
    assert!(a.at("isIncomplete").is_true());
}

// ── 7. signature help ────────────────────────────────────────────────────

/// The signatures; the one that is meant with its argument in `[]`.
fn signatures(marked: &str) -> Vec<String> {
    let (_, a) = ask("signatureHelp", marked);
    let one = a.at("activeSignature").num().unwrap_or(99) as usize;
    let show = |(i, s): (usize, &Json)| {
        let text = s.at("label").str().unwrap().to_string();
        let arg = a.at("activeParameter").num().unwrap() as usize;
        match s.at("parameters").list().get(arg).filter(|_| i == one) {
            Some(p) => {
                let at = |k: usize| p.at("label").list()[k].num().unwrap() as usize;
                format!("* {}[{}]{}", &text[..at(0)], &text[at(0)..at(1)], &text[at(1)..])
            }
            None if i == one => format!("* {text}"),
            None => text,
        }
    };
    a.at("signatures").list().iter().enumerate().map(show).collect()
}

const ADD: &str = "class Adder { public static int Add(int a, int b) => a + b; public static int Add(int a, String why, bool c = true) => a; public this(int n) { } }";

#[test]
fn all_overloads_and_the_argument() {
    let all = signatures(&main_of(ADD, "Adder.Add(1, |"));
    assert_eq!(all.len(), 2);
    assert!(all[0].starts_with("* ") && all[0].contains("[int b]"), "{all:?}");
    let all = signatures(&main_of(ADD, "Adder.Add(1, \"a\"|)"));
    assert!(all.iter().any(|s| s.starts_with("* ") && s.contains("[String why]")), "{all:?}");
    let all = signatures(&main_of(ADD, "Adder.Add(1, \"a\", |\n\t\tint b = 2;"));
    assert!(all.iter().any(|s| s.starts_with("* ") && s.contains("[bool c = true]")), "{all:?}");
}

#[test]
fn the_call_around_a_call() {
    let all = signatures(&main_of(ADD, "Adder.Add(Math.Max(1, 2), |);"));
    assert!(all[0].contains("[int b]"), "{all:?}");
    let all = signatures(&main_of(ADD, "Adder.Add((1 + |), 2);"));
    assert!(all.iter().any(|s| s.contains("[int a]")), "{all:?}");
}

#[test]
fn constructors_delegates_and_mixins() {
    let all = signatures(&main_of(ADD, "let a = new Adder(|"));
    assert!(all.len() == 1 && all[0].contains("[int n]"), "{all:?}");
    let all = signatures(&main_of(ADD, "delegate int(int a, float b) d = null; d(1, |);"));
    assert!(all.len() == 1 && all[0].contains("[float]"), "{all:?}");
    let all = signatures(&main_of("class M { public static mixin Twice(int a) { a * 2 } }", "int x = M.Twice!(|);"));
    assert!(all.len() == 1 && all[0].contains("int a"), "{all:?}");
}

#[test]
fn a_generic_method_and_a_named_argument() {
    let all = signatures(&main_of("class G { public static T Pick<T>(T a, T b) => a; }", "G.Pick<int>(1, |);"));
    assert!(all[0].contains("b]"), "{all:?}");
    let all = signatures(&main_of(ADD, "Adder.Add(b: |)"));
    assert!(all.iter().any(|s| s.contains("[int b]")), "{all:?}");
}

#[test]
fn no_call_is_here() {
    for s in ["if (|) { }", "int a = 1; |", "Adder.Add(1, 2);|", "// f(|"] {
        assert_eq!(ask("signatureHelp", &main_of(ADD, s)).1, Json::Null, "{s}");
    }
}

// ── 8. symbols ───────────────────────────────────────────────────────────

#[test]
fn the_symbols_of_a_file() {
    let src = format!("namespace Shop\n{{\n{SHOP}}}\n");
    let mut c = Client::with(&src);
    let a = c.ask("textDocument/documentSymbol", map([("textDocument", doc(URI))])).unwrap();
    let names = |l: &Json| l.list().iter().map(|s| s.at("name").str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(names(&a), ["Shop"]);
    let types = a.list()[0].at("children");
    assert_eq!(names(types), ["Item", "Shape", "Plain"]);
    assert_eq!(names(types.list()[0].at("children")), ["mCount", "Take", "Price", "mSecret", "mKept", "Make"]);
    assert_eq!(line_at(&src, types.list()[0].at("selectionRange")), "public class [Item]<T>");
}

#[test]
fn the_symbols_as_a_list() {
    let mut c = Client::raw();
    c.ask("initialize", map([])).unwrap();
    c.open(URI, SHOP);
    let a = c.ask("textDocument/documentSymbol", map([("textDocument", doc(URI))])).unwrap();
    let take = a.list().iter().find(|s| s.at("name").str() == Some("Take")).unwrap();
    assert_eq!(take.at("containerName").str(), Some("Item"));
    assert_eq!(take.at("location").at("uri").str(), Some(URI));
}

#[test]
fn symbols_of_the_workspace() {
    let mut c = Client::raw();
    c.file("P/BeefProj.toml", "FileVersion = 1\n");
    c.file("P/src/A.bf", "class FileReader { void GetFileName() { } }");
    c.file("P/src/B.bf", "class Frame { }");
    let root = uri(&c.dir.join("P"));
    c.ask("initialize", map([("rootUri", root.into())])).unwrap();
    let mut find = |q: &str| {
        let a = c.ask("workspace/symbol", map([("query", q.into())])).unwrap();
        a.list().iter().map(|s| s.at("name").str().unwrap().to_string()).collect::<Vec<_>>()
    };
    assert_eq!(find("gfn"), ["GetFileName"]);
    assert_eq!(find("fr"), ["Frame", "FileReader"]);
    assert_eq!(find("").len(), 3);
}

// ── 9. rename ────────────────────────────────────────────────────────────

/// The text with a name changed, or why not.
fn renamed(marked: &str, new: &str) -> Result<String, String> {
    let (src, place) = caret(marked);
    let mut c = Client::with(&src);
    let q = map([("textDocument", doc(URI)), ("position", place), ("newName", new.into())]);
    let a = c.ask("textDocument/rename", q).map_err(|e| e.1)?;
    Ok(edited(&src, a.at("changes").at(URI)))
}

fn edited(src: &str, edits: &Json) -> String {
    let byte = |p: &Json| {
        let line = p.at("line").num().unwrap() as usize;
        let from = if line == 0 { 0 } else { src.match_indices('\n').nth(line - 1).unwrap().0 + 1 };
        let mut left = p.at("character").num().unwrap() as usize;
        let mut at = from;
        for c in src[from..].chars() {
            if left == 0 {
                break;
            }
            left -= c.len_utf16();
            at += c.len_utf8();
        }
        at
    };
    let mut out = src.to_string();
    for e in edits.list().iter().rev() {
        out.replace_range(byte(e.at("range").at("start"))..byte(e.at("range").at("end")), e.at("newText").str().unwrap());
    }
    out
}

#[test]
fn a_local_and_a_field_have_other_names() {
    let src = main_of("class A { public int mX; }", "int x = 1; let a = scope A(); a.mX = x; x|++; // x");
    assert_eq!(renamed(&src, "y").unwrap(), main_of("class A { public int mX; }", "int y = 1; let a = scope A(); a.mX = y; y++; // x"));
    let src = main_of("class A { public int mX; int F() => mX; }", "int mX = 1; scope A().mX| = mX;");
    assert_eq!(renamed(&src, "mY").unwrap(), main_of("class A { public int mY; int F() => mY; }", "int mX = 1; scope A().mY = mX;"));
}

#[test]
fn an_override_and_an_interface_are_renamed_whole() {
    let decls = |n: &str| format!("interface I {{ void {n}(); }}\nclass A : I {{ public virtual void {n}() {{ }} }}\nclass B : A {{ public override void {n}() {{ base.{n}(); }} }}\nclass C {{ public void Go() {{ }} }}");
    let src = main_of(&decls("Go"), "scope B().Go|(); scope C().Go();");
    assert_eq!(renamed(&src, "Run").unwrap(), main_of(&decls("Run"), "scope B().Run(); scope C().Go();"));
}

#[test]
fn a_name_in_several_files() {
    let mut c = Client::new();
    c.file("P/BeefProj.toml", "FileVersion = 1\n");
    let (ta, tb) = ("class A { public static int One() => 1; }", "class B { int mX = A.One(); }");
    let a = c.file("P/src/A.bf", ta);
    let b = c.file("P/src/B.bf", tb);
    c.open(&a, ta);
    let q = map([("textDocument", doc(&a)), ("position", position(ta, ta.find("One").unwrap())), ("newName", "First".into())]);
    let r = c.ask("textDocument/rename", q).unwrap();
    assert_eq!(edited(ta, r.at("changes").at(&a)), "class A { public static int First() => 1; }");
    assert_eq!(edited(tb, r.at("changes").at(&b)), "class B { int mX = A.First(); }");
}

#[test]
fn what_cannot_be_renamed() {
    let no = |body: &str, new: &str| renamed(&main_of("class A { public int mX; public int mY; }", body), new).unwrap_err();
    assert!(no("Console.Write|Line();", "Say").contains("corlib"));
    assert!(no("scope A().mX| = 1;", "mY").contains("mY"));
    assert!(no("scope A().mX| = 1;", "2x").contains("not a name"));
    assert!(no("scope A().mX| = 1;", "return").contains("word"));
    assert!(no("int a = 1; int b = 2; a|++; b++;", "b").contains('b'));
    assert!(no("int a = 1; a|++; int c = (;", "b").contains("cannot be read"));
    assert!(no("re|turn 0;", "b").contains("word"));
}

#[test]
fn prepare_rename_gives_the_name() {
    let (src, a) = ask("prepareRename", &main_of("", "int abc = 1; ab|c++;"));
    assert_eq!(a.at("placeholder").str(), Some("abc"));
    assert_eq!(line_at(&src, a.at("range")), "int abc = 1; [abc]++;");
}

// ── quickly ──────────────────────────────────────────────────────────────

#[test]
fn changes_that_follow_one_another_are_looked_at_once() {
    let src = main_of("", "int a = 1; a++;");
    let mut c = Client::with(&src);
    c.faults_of(1);
    for v in 2..=60 {
        c.whole(URI, v, &format!("{src}// {}\n", "x".repeat(v as usize)));
    }
    c.faults_of(60);
    let told = c.notes.iter().filter(|n| n.at("method").str() == Some("textDocument/publishDiagnostics")).count();
    assert!(told < 30, "{told}");
}

#[test]
fn a_parameter_after_a_types_name_is_a_field_too() {
    let src = main_of("class A : this(int size, int many = 0);", "let a = scope A(1); int b = a.siz|e; b++;");
    assert_eq!(renamed(&src, "big").unwrap(), main_of("class A : this(int big, int many = 0);", "let a = scope A(1); int b = a.big; b++;"));
}

// ── more ─────────────────────────────────────────────────────────────────

#[test]
fn the_colours_of_names() {
    let mut c = Client::with("class A\n{\n\tint mé;\n\tint B(int n) => mé + n;\n}\n");
    let a = c.ask("textDocument/semanticTokens/full", map([("textDocument", doc(URI))])).unwrap();
    let n: Vec<u32> = a.at("data").list().iter().map(|n| n.num().unwrap()).collect();
    let all: Vec<&[u32]> = n.chunks(5).collect();
    // `A`, `int`, `mé`, `int`, `B`, `int`, `n`, `mé`, `n`.
    assert_eq!(all, [[0, 6, 1, 1, 1], [2, 1, 3, 5, 0], [0, 4, 2, 7, 1], [1, 1, 3, 5, 0], [0, 4, 1, 8, 1], [0, 2, 3, 5, 0], [0, 4, 1, 10, 1], [0, 6, 2, 7, 0], [0, 5, 1, 10, 0]]);
}

#[test]
fn a_using_that_is_missing() {
    let src = "// a program\nusing System;\nclass A { List<int> mL; String mS; }\nnamespace Far.Off { class Thing { } }\nclass B { Thing mT; }\n";
    let mut c = Client::with(src);
    let mut fix = |w: &str| {
        let at = position(src, src.find(w).unwrap());
        let q = map([("textDocument", doc(URI)), ("range", map([("start", at.clone()), ("end", at)])), ("context", map([("diagnostics", Json::List(Vec::new()))]))]);
        let a = c.ask("textDocument/codeAction", q).unwrap();
        a.list().iter().map(|f| (f.at("title").str().unwrap().to_string(), edited(src, f.at("edit").at("changes").at(URI)))).collect::<Vec<_>>()
    };
    let one = fix("List<");
    assert_eq!(one.len(), 1);
    assert_eq!(one[0].0, "using System.Collections;");
    assert!(one[0].1.starts_with("// a program\nusing System;\nusing System.Collections;\nclass A"));
    assert_eq!(fix("Thing mT")[0].0, "using Far.Off;");
    assert!(fix("String mS").is_empty());
}

#[test]
fn what_a_type_and_a_switch_leave_out() {
    let src = "using System;
interface I<T>
{
	int Cmp(T o, ref int b);
	int P { get; set; }
	void Def() { }
}
abstract class Q
{
	public abstract int Ab(String s);
	protected abstract void Ac();
	public abstract float R { get; }
}
class W : Q, I<int>
{
	public int mA;
}
class V : Q { }
enum E { case A; case B; case C(int n); }
class Program
{
	static int32 Main()
	{
		E e = .A;
		switch (e)
		{
		case .A: break;
		}
		return 0;
	}
}
";
    let fixed = |src: &str, at: &str| {
        let mut c = Client::with(src);
        let p = position(src, src.find(at).unwrap());
        let a = c.ask("textDocument/codeAction", map([("textDocument", doc(URI)), ("range", map([("start", p.clone()), ("end", p)]))])).unwrap();
        assert_eq!(a.list().len(), 1, "at `{at}`");
        edited(src, a.list()[0].at("edit").at("changes").at(URI))
    };
    let one = fixed(src, "W : Q");
    let has = "\tpublic int mA;\n\tpublic override int Ab(String s) => default;\n\tprotected override void Ac() { }\n\tpublic override float R { get => default; }\n\tpublic int Cmp(int o, ref int b) => default;\n\tpublic int P { get => default; set { } }\n}\n";
    assert!(one.contains(has), "{one}");
    let two = fixed(&one, "V : Q");
    assert!(two.contains("class V : Q {\n\tpublic override int Ab"), "{two}");
    let three = fixed(&two, "switch (e)");
    assert!(three.contains("\t\tcase .A: break;\n\t\tcase .B:\n\t\tcase .C:\n\t\t}\n"), "{three}");
    let mut c = Client::with(&three);
    assert_eq!(c.faults_of(1), Vec::<String>::new(), "{three}");
}

// ── 11. fixes: what is used and is not there, which is meant, what is not needed ──

/// The fixes at `at`, each its title and the text it makes, once the editor
/// was told of a mistake with `fault` in it.
fn fixes_at(src: &str, fault: &str, at: &str) -> Vec<(String, String)> {
    let mut c = Client::with(src);
    if fault.is_empty() {
        c.faults_of(1);
    } else {
        c.faults(URI, |f, _| f.iter().any(|x| x.contains(fault)));
    }
    let p = position(src, src.find(at).unwrap_or_else(|| panic!("no `{at}`")));
    let q = map([("textDocument", doc(URI)), ("range", map([("start", p.clone()), ("end", p)])), ("context", map([("diagnostics", Json::List(Vec::new()))]))]);
    let a = c.ask("textDocument/codeAction", q).unwrap();
    a.list().iter().map(|f| (f.at("title").str().unwrap().to_string(), edited(src, f.at("edit").at("changes").at(URI)))).collect()
}

/// The text that the fix at `at` whose title has `title` makes.
#[track_caller]
fn fixed_at(src: &str, fault: &str, at: &str, title: &str) -> String {
    let all = fixes_at(src, fault, at);
    let titles: Vec<&String> = all.iter().map(|f| &f.0).collect();
    all.iter().find(|f| f.0.contains(title)).unwrap_or_else(|| panic!("no `{title}` in {titles:?}")).1.clone()
}

/// `newbf check` finds nothing wrong with it.
#[track_caller]
fn compiles(src: &str) {
    static N: AtomicU32 = AtomicU32::new(0);
    let path = std::env::temp_dir().join(format!("newbf-fixed-{}-{}.bf", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    std::fs::write(&path, src).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_newbf-driver")).arg("check").arg(&path).output().unwrap();
    let _ = std::fs::remove_file(&path);
    let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success() && !said.contains("error"), "{said}\n{src}");
}

#[test]
fn a_field_a_property_and_a_method_that_are_used_and_not_there() {
    let src = main_of("class A\n{\n\tpublic int mX;\n}", "let a = scope A(); a.Count = 3; int n = a.Size + a.mX; a.Go(n, \"s\"); A.Make();");
    let one = fixed_at(&src, "`Count`", "Count", "Make a field `Count` in `A`");
    assert!(one.contains("\tpublic int mX;\n\tpublic int Count;\n}"), "{one}");
    let two = fixed_at(&one, "`Size`", "Size", "Make a property `Size` in `A`");
    assert!(two.contains("\tpublic int Count;\n\tpublic int Size { get; set; }\n}"), "{two}");
    let three = fixed_at(&two, "`Go`", "Go(", "Make a method `Go` in `A`");
    assert!(three.contains("\tpublic void Go(int n, String p2) { }\n}"), "{three}");
    let four = fixed_at(&three, "`Make`", "Make", "Make a method `Make` in `A`");
    assert!(four.contains("\tpublic static void Make() { }\n}"), "{four}");
    compiles(&four);
    // (Nothing is made of what is there.)
    assert!(fixes_at(&four, "", "mX;").is_empty());
}

#[test]
fn a_name_in_a_method_that_is_not_there() {
    let decls = "class B\n{\n\tint mK;\n\tpublic void M()\n\t{\n\t\tmK = Total + 1;\n\t\tShow(mK);\n\t}\n}";
    let src = main_of(decls, "scope B().M();");
    let one = fixed_at(&src, "`Total`", "Total", "Make a field `Total` in `B`");
    assert!(one.contains("\t}\n\tpublic int Total;\n}"), "{one}");
    let two = fixed_at(&one, "`Show`", "Show", "Make a method `Show` in `B`");
    assert!(two.contains("\tpublic int Total;\n\tpublic void Show(int mK) { }\n}"), "{two}");
    compiles(&two);
}

#[test]
fn a_constructor_that_is_not_there() {
    let src = main_of("class A\n{\n\tpublic int mX;\n}", "let a = scope A(4, \"s\"); a.mX++;");
    let one = fixed_at(&src, "constructor", "A(4", "Make a constructor `A(int p1, String p2)`");
    assert!(one.contains("\tpublic int mX;\n\tpublic this(int p1, String p2) { }\n}"), "{one}");
    compiles(&one);
    // (Where the mistake is said, at the arguments, as an editor asks there.)
    assert_eq!(fixed_at(&src, "constructor", "4, \"s\"", "Make a constructor"), one);
    // (Nor of another mistake in its arguments.)
    let other = main_of("class A\n{\n\tpublic int mX;\n\tpublic this(int x) { mX = x; }\n}", "let a = scope A(Total); a.mX++;");
    assert!(!fixes_at(&other, "`Total`", "Total").iter().any(|f| f.0.contains("constructor")));
}

#[test]
fn a_case_that_is_not_there() {
    let src = main_of("enum Col { Red, Green }\nenum E\n{\n\tcase A;\n\tcase B(int n);\n}", "Col c = .Blue; Col d = Col.Pink; E e = .C; e = .A; if (c == d) { }");
    let one = fixed_at(&src, "`Blue`", "Blue", "Make a case `Blue` in `Col`");
    assert!(one.contains("enum Col { Red, Green, Blue }"), "{one}");
    let two = fixed_at(&one, "`Pink`", "Pink", "Make a case `Pink` in `Col`");
    assert!(two.contains("enum Col { Red, Green, Blue, Pink }"), "{two}");
    let three = fixed_at(&two, "`C`", "C; e =", "Make a case `C` in `E`");
    assert!(three.contains("\tcase B(int n);\n\tcase C;\n}"), "{three}");
    compiles(&three);
}

#[test]
fn which_of_two_types_is_meant() {
    let src = "namespace X { class Thing { } }\nnamespace Y { class Thing { } }\nnamespace Z\n{\n\tusing X;\n\tusing Y;\n\tclass Program\n\t{\n\t\tpublic static int32 Main()\n\t\t{\n\t\t\tThing t = null;\n\t\t\treturn 0;\n\t\t}\n\t}\n}\n";
    let all = fixes_at(src, "`Thing`", "Thing t");
    assert_eq!(all.iter().map(|f| f.0.as_str()).collect::<Vec<_>>(), ["`X.Thing`", "`Y.Thing`"]);
    let one = &all[1].1;
    assert!(one.contains("\t\t\tY.Thing t = null;\n"), "{one}");
    compiles(one);
}

#[test]
fn a_using_that_nothing_needs() {
    let src = "using System;\nusing System.Collections;\nusing Far;\nnamespace Far { class T { } }\nclass Program\n{\n\tpublic static int32 Main()\n\t{\n\t\tString s = scope .();\n\t\ts.Append(\"x\");\n\t\treturn 0;\n\t}\n}\n";
    let one = fixed_at(src, "", "using Far", "Take away `using Far;`");
    assert_eq!(one, src.replace("using Far;\n", ""));
    compiles(&one);
    // (What a name of the file is of, and what NewBF's corlib does not say
    // the namespace of, are kept.)
    assert!(fixes_at(src, "", "using System;").is_empty());
    assert!(fixes_at(src, "", "using System.Collections").is_empty());
    let used = src.replace("\t\treturn 0;", "\t\tlet t = scope T();\n\t\treturn 0;");
    assert!(fixes_at(&used, "", "using Far").is_empty());
}

// ── 12. what `#if` leaves out ────────────────────────────────────────────

/// A `BeefProj.toml` whose files have `names`, on every platform.
fn project_with(names: &str) -> String {
    ["macOS", "Linux64", "Win64"].map(|p| format!("[Configs.Debug.{p}]\nPreprocessorMacros = [\n\t{names}\n]\n")).concat()
}

#[test]
fn names_of_the_branch_that_is_compiled() {
    let src = "class A\n{\n#if NEW\n\tpublic static int Fresh() => 1;\n#else\n\tpublic static int Stale() => 2;\n#endif\n\tstatic int F() => Fresh();\n\tstatic int G() => A.Stale();\n}\n";
    let mut c = Client::new();
    let toml = c.file("P/BeefProj.toml", &project_with("\"NEW\""));
    let a = c.file("P/src/A.bf", src);
    c.open(&a, src);
    let at = |what: &str| map([("textDocument", doc(&a)), ("position", position(src, src.rfind(what).unwrap()))]);
    let look = |c: &mut Client| {
        let found = |c: &mut Client, what| c.ask("textDocument/definition", at(what)).unwrap().at("range").at("start").at("line").num();
        let offered = labels(&c.ask("textDocument/completion", at("Stale")).unwrap());
        let symbols = c.ask("textDocument/documentSymbol", map([("textDocument", doc(&a))])).unwrap().to_string();
        let has = |n: &str| (offered.iter().any(|o| o == n), symbols.contains(n));
        (found(c, "Fresh"), found(c, "Stale"), has("Fresh"), has("Stale"))
    };
    let all = c.faults(&a, |f, _| !f.is_empty());
    assert!(all.len() == 1 && all[0].starts_with("8:") && all[0].contains("Stale"), "{all:?}");
    assert_eq!(look(&mut c), (Some(3), None, (true, true), (false, false)));
    // The other branch, by a change of the project's settings.
    c.file("P/BeefProj.toml", &project_with("\"OLD\""));
    let changed = map([("uri", toml.into()), ("type", 2u32.into())]);
    c.tell("workspace/didChangeWatchedFiles", map([("changes", vec![changed].into())]));
    let all = c.faults(&a, |f, _| !f.is_empty() && !f[0].contains("Stale"));
    assert!(all.len() == 1 && all[0].starts_with("7:") && all[0].contains("Fresh"), "{all:?}");
    assert_eq!(look(&mut c), (None, Some(5), (false, false), (true, true)));
}

#[test]
fn each_project_of_a_workspace_has_its_names() {
    let mut c = Client::new();
    c.file("W/BeefSpace.toml", "Projects = {App = {Path = \"App\"}, Lib = {Path = \"Lib\"}}\n[Workspace]\nStartupProject = \"App\"\n");
    c.file("W/App/BeefProj.toml", "Dependencies = {corlib = \"*\", Lib = \"*\"}\n");
    c.file("W/Lib/BeefProj.toml", &project_with("\"OWN\","));
    c.file("W/Lib/src/Lib.bf", "public class Lib {\n#if OWN && !DEBUG\npublic static int Do() => 3;\n#endif\n}");
    let src = "class App\n{\n#if DEBUG && !OWN && BF_DEPENDS_LIB\n\tint mX = Lib.Do();\n#else\n\tint mX = wrong;\n#endif\n\tint mY = Lib.No();\n}\n";
    let app = c.file("W/App/src/App.bf", src);
    c.open(&app, src);
    // What the server sees at once, and what its check of the whole program does.
    let all = c.faults(&app, |f, _| !f.is_empty());
    assert!(all.len() == 1 && all[0].starts_with("7:"), "{all:?}");
    c.whole(&app, 2, &src.replace("No()", "Do()"));
    c.faults(&app, |f, v| f.is_empty() && v.num() == Some(2));
    let hover = c.ask("textDocument/hover", map([("textDocument", doc(&app)), ("position", position(src, src.find("Do()").unwrap()))])).unwrap();
    assert!(hover.to_string().contains("Do"), "{hover}");
}

#[test]
fn the_command_line_of_the_server() {
    let mut c = Client::raw_as(&["lsp", "-D", "ONE", "--release"]);
    c.ask("initialize", map([])).unwrap();
    c.tell("initialized", map([]));
    // (Once by the server, and by the process that it starts for a check.)
    let src = "class A {\n#if ONE && RELEASE && !DEBUG\n\tint mA = wrong;\n#endif\n\t[System.Comptime] static int F() {\n#if !ONE\n\t\treturn wrong;\n#endif\n\t\treturn 1;\n\t}\n\tint mB = F();\n}\n";
    c.open(URI, src);
    let all = c.faults(URI, |f, _| !f.is_empty());
    assert!(all.len() == 1 && all[0].starts_with("2:"), "{all:?}");
    c.whole(URI, 2, &src.replace("int mA = wrong", "int mA = 1"));
    c.faults(URI, |f, v| f.is_empty() && v.num() == Some(2));
}

#[test]
fn brackets_of_both_branches() {
    offers("using System;\nclass P { int mOne;\n#if NO\n void F(int b) { G((b,\n#else\n void F(int a) {\n#endif\n |\n}\n}", &["a", "mOne"], &["b"]);
    assert!(offered("#if DE|\n#endif\nclass P { }").is_empty());
    let (_, a) = ask("signatureHelp", "class P { static void G(int a, int b) { }\nstatic void F() { G(\n#if NO\n 1, (2,\n#endif\n 3, |); } }");
    assert_eq!(a.at("activeParameter").num(), Some(1), "{a}");
}

#[test]
fn directives_that_are_wrong() {
    let mut c = Client::with("#if DEBUG\n#warning mind this\n#elif\n#error not this\n#endif\n#endif\nclass A { }\n#frob\n#if true\n");
    let all = c.faults_of(1);
    let starts: Vec<&str> = all.iter().map(|f| f.split(": ").next().unwrap()).collect();
    assert_eq!(starts, ["1:0-1:18 warning", "2:0-2:5 error", "5:0-5:6 error", "7:0-7:5 error", "8:0-8:8 warning"], "{all:?}");
}
