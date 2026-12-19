//! N48: the language server of NewBF, for any editor that speaks the Language
//! Server Protocol: JSON-RPC on the standard input and output.
//!
//! One thread reads what the editor sends; the one that answers takes it in
//! its order, on a big stack. It looks at the whole program again when nothing
//! more is waiting. What the check of the compiler says beyond that comes from
//! another process (`whole.rs`), which may be stopped.

mod answers;
mod corlib;
mod edit;
mod faults;
pub mod json;
mod lines;
mod matching;
mod scan;
mod store;
mod whole;

use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use json::{Json, map};
use store::{Key, Snap, Store};

/// Serve until the editor ends it; what the process is to exit with.
pub fn serve() -> i32 {
    if let Some(code) = whole::asked() {
        return code;
    }
    // (One line of it for the editor's log: the answer says it too.)
    std::panic::set_hook(Box::new(|info| {
        eprintln!("newbf lsp: {}", info.to_string().replace('\n', " "));
    }));
    on_a_big_stack(|| {
        let (tx, rx) = channel();
        let cancelled = Cancelled::default();
        let (mine, set) = (tx.clone(), cancelled.clone());
        std::thread::spawn(move || listen(&mut BufReader::new(std::io::stdin()), &mine, &set));
        Server::new(tx, cancelled, Box::new(std::io::stdout())).run(&rx)
    })
    .unwrap_or(1)
}

/// Run `f` where a program that is deep in itself has room: the parser and the
/// checker go down with it.
fn on_a_big_stack<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    // (What is made is said for a thread.)
    let build = newbf_parser::names::build();
    let f = move || {
        newbf_parser::names::set_build(build);
        f()
    };
    let f = Arc::new(Mutex::new(Some(f)));
    for size in [1 << 30, 256 << 20, 64 << 20] {
        let f = f.clone();
        let run = move || f.lock().unwrap_or_else(PoisonError::into_inner).take().map(|f| f());
        if let Ok(t) = std::thread::Builder::new().stack_size(size).spawn(run) {
            return t.join().ok().flatten();
        }
    }
    None
}

/// The requests that the editor wants no answer to any more.
type Cancelled = Arc<Mutex<HashSet<String>>>;

enum Note {
    Said(Json),
    /// What is no message.
    Wrong(String),
    End,
    Checked(u64, Option<whole::Found>),
}

/// Read what the editor sends, until it ends.
fn listen(from: &mut impl BufRead, to: &Sender<Note>, cancelled: &Cancelled) {
    loop {
        let note = match message(from) {
            Ok(Some(text)) => match Json::read(&text) {
                Ok(j) => {
                    if j.at("method").str() == Some("$/cancelRequest") {
                        cancelled.lock().unwrap_or_else(PoisonError::into_inner).insert(j.at("params").at("id").to_string());
                    }
                    Note::Said(j)
                }
                Err(e) => Note::Wrong(e),
            },
            Ok(None) | Err(_) => Note::End,
        };
        let end = matches!(note, Note::End);
        if to.send(note).is_err() || end {
            return;
        }
    }
}

/// The next message: lines of a head, an empty one, and as many bytes as the
/// head says.
fn message(from: &mut impl BufRead) -> std::io::Result<Option<String>> {
    let mut length: Option<u64> = None;
    loop {
        let mut line = Vec::new();
        if from.read_until(b'\n', &mut line)? == 0 {
            return Ok(None);
        }
        let line = String::from_utf8_lossy(&line);
        let line = line.trim();
        if let Some((k, v)) = line.split_once(':')
            && k.trim().eq_ignore_ascii_case("content-length")
        {
            length = v.trim().parse().ok();
        }
        if line.is_empty()
            && let Some(n) = length
        {
            let mut b = Vec::new();
            from.take(n).read_to_end(&mut b)?;
            return Ok((b.len() as u64 == n).then(|| String::from_utf8_lossy(&b).into_owned()));
        }
    }
}

/// Why there is no answer: the protocol's number, and the words.
pub(crate) type No = (i32, String);
const NOT_YET: i32 = -32002;
const NO_REQUEST: i32 = -32600;
const NO_METHOD: i32 = -32601;
const INSIDE: i32 = -32603;
const CANCELLED: i32 = -32800;
pub(crate) const REFUSED: i32 = -32803;

/// What is to be done for a program when nothing is waiting.
#[derive(Default)]
struct Due {
    look: Option<Instant>,
    /// The check that makes it, with its `[Comptime]` methods or without.
    whole: Option<(Instant, bool)>,
}

/// How long after the last change a program is looked at, and made.
const SOON: Duration = Duration::from_millis(15);
const LATER: Duration = Duration::from_millis(400);
/// A program that is made in less is made at once.
const SHORT: Duration = Duration::from_millis(200);

struct Checking {
    turn: u64,
    key: Key,
    snap: Rc<Snap>,
    run: bool,
    since: Instant,
    by: whole::Running,
}

/// What the editor can do.
#[derive(Default)]
pub(crate) struct Can {
    pub markdown: bool,
    pub nested: bool,
    pub versions: bool,
}

pub(crate) struct Server {
    pub store: Store,
    pub can: Can,
    /// The folders that the editor has open.
    pub folders: Vec<std::path::PathBuf>,
    /// The comments of the names that were offered last.
    pub offered: (u32, Vec<String>),
    faults: HashMap<Key, faults::Faults>,
    /// What the editor was told of each file, and for which program.
    pub(crate) published: HashMap<String, (Key, Json)>,
    due: HashMap<Key, Due>,
    /// How long it took to look at each program.
    took: HashMap<Key, Duration>,
    made: HashMap<Key, Duration>,
    checking: Option<Checking>,
    turn: u64,
    tx: Sender<Note>,
    out: std::cell::RefCell<Box<dyn Write>>,
    cancelled: Cancelled,
    ready: bool,
    over: bool,
}

/// The answers alone, for tests: what fails in one fails here.
pub struct Session(Server);

impl Session {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Session {
        let mut s = Server::new(channel().0, Cancelled::default(), Box::new(std::io::sink()));
        s.initialize(&Json::Null);
        Session(s)
    }

    /// The editor has `src` for the file now.
    pub fn open(&mut self, uri: &str, src: &str) {
        self.0.store.open(uri, src.to_string(), Json::Null);
    }

    pub fn ask(&mut self, method: &str, params: &Json) -> Result<Json, String> {
        self.0.answer(method, params).map_err(|no| no.1)
    }

    /// The place of the byte `at`, as the protocol has it.
    pub fn position(src: &str, at: usize) -> Json {
        let (line, unit) = lines::Lines::of(src).place(src, at as u32);
        map([("line", line.into()), ("character", unit.into())])
    }
}

impl Server {
    fn new(tx: Sender<Note>, cancelled: Cancelled, out: Box<dyn Write>) -> Server {
        Server {
            store: Store::default(),
            can: Can::default(),
            folders: Vec::new(),
            offered: (0, Vec::new()),
            faults: HashMap::new(),
            published: HashMap::new(),
            due: HashMap::new(),
            took: HashMap::new(),
            made: HashMap::new(),
            checking: None,
            turn: 0,
            tx,
            out: out.into(),
            cancelled,
            ready: false,
            over: false,
        }
    }

    fn run(&mut self, rx: &Receiver<Note>) -> i32 {
        loop {
            let note = match rx.try_recv() {
                Ok(n) => n,
                Err(TryRecvError::Disconnected) => return 1,
                Err(TryRecvError::Empty) => match self.next() {
                    None => match rx.recv() {
                        Ok(n) => n,
                        Err(_) => return 1,
                    },
                    Some(when) => match rx.recv_timeout(when.saturating_duration_since(Instant::now())) {
                        Ok(n) => n,
                        Err(RecvTimeoutError::Timeout) => {
                            self.work();
                            continue;
                        }
                        Err(RecvTimeoutError::Disconnected) => return 1,
                    },
                },
            };
            match note {
                Note::End => return i32::from(!self.over),
                Note::Wrong(why) => self.send_no(&Json::Null, -32700, &format!("no JSON: {why}")),
                Note::Said(j) => {
                    if j.at("method").str() == Some("exit") {
                        return i32::from(!self.over);
                    }
                    self.said(&j);
                }
                Note::Checked(turn, found) => self.checked(turn, found),
            }
        }
    }

    fn send(&self, what: Json) {
        let text = what.to_string();
        let mut out = self.out.borrow_mut();
        // (An editor that is gone ends the input too.)
        let _ = write!(out, "Content-Length: {}\r\n\r\n{text}", text.len());
        let _ = out.flush();
    }

    fn send_no(&self, id: &Json, code: i32, why: &str) {
        let error = map([("code", Json::Num(f64::from(code))), ("message", why.into())]);
        self.send(map([("jsonrpc", "2.0".into()), ("id", id.clone()), ("error", error)]));
    }

    fn notice(&self, method: &str, params: Json) {
        self.send(map([("jsonrpc", "2.0".into()), ("method", method.into()), ("params", params)]));
    }

    fn said(&mut self, j: &Json) {
        let (id, params) = (j.at("id"), j.at("params"));
        // (An answer to something we asked: we ask nothing.)
        let Some(method) = j.at("method").str() else {
            if j.at("result").is_null() && j.at("error").is_null() {
                self.send_no(id, NO_REQUEST, "no method");
            }
            return;
        };
        if id.is_null() {
            let done = catch_unwind(AssertUnwindSafe(|| self.told(method, params)));
            if let Ok(Err(why)) = done {
                self.notice("window/logMessage", map([("type", 2u32.into()), ("message", format!("{method}: {why}").into())]));
            }
            return;
        }
        let gone = self.cancelled.lock().unwrap_or_else(PoisonError::into_inner).remove(&id.to_string());
        let answer = if gone {
            Err((CANCELLED, "cancelled".to_string()))
        } else if method == "initialize" {
            Ok(self.initialize(params))
        } else if !self.ready {
            Err((NOT_YET, "`initialize` comes first".to_string()))
        } else if self.over {
            Err((NO_REQUEST, "the server is shut down".to_string()))
        } else if method == "shutdown" {
            self.over = true;
            self.due.clear();
            self.checking = None;
            Ok(Json::Null)
        } else {
            catch_unwind(AssertUnwindSafe(|| self.answer(method, params))).unwrap_or_else(|e| {
                let why = e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()));
                Err((INSIDE, format!("NewBF itself failed here: {}", why.unwrap_or_default())))
            })
        };
        match answer {
            Ok(result) => self.send(map([("jsonrpc", "2.0".into()), ("id", id.clone()), ("result", result)])),
            Err((code, why)) => self.send_no(id, code, &why),
        }
    }

    fn initialize(&mut self, params: &Json) -> Json {
        let can = params.at("capabilities").at("textDocument");
        let has = |l: &Json, w: &str| l.list().iter().any(|f| f.str() == Some(w));
        self.can = Can {
            markdown: has(can.at("hover").at("contentFormat"), "markdown"),
            nested: can.at("documentSymbol").at("hierarchicalDocumentSymbolSupport").is_true(),
            versions: params.at("capabilities").at("workspace").at("workspaceEdit").at("documentChanges").is_true(),
        };
        let folders = params.at("workspaceFolders").list().iter().filter_map(|f| f.at("uri").str());
        let folders: Vec<&str> = folders.chain(params.at("rootUri").str()).collect();
        self.folders = folders.into_iter().filter_map(store::path_of).collect();
        self.folders.extend(params.at("rootPath").str().map(Into::into));
        // Folders that are a program each, as `newbf run FOLDER` has them.
        let programs = params.at("initializationOptions").at("programs").list().iter().filter_map(|p| p.str().map(|s| store::real(std::path::Path::new(s)))).collect();
        self.store.programs_in = programs;
        self.ready = true;
        let yes = || Json::Bool(true);
        let list = |l: &[&str]| l.iter().map(|s| Json::from(*s)).collect::<Vec<_>>().into();
        let capabilities = map([
            ("positionEncoding", "utf-16".into()),
            ("textDocumentSync", map([("openClose", yes()), ("change", 2u32.into()), ("save", yes())])),
            ("hoverProvider", yes()),
            ("definitionProvider", yes()),
            ("referencesProvider", yes()),
            ("documentHighlightProvider", yes()),
            ("documentSymbolProvider", yes()),
            ("workspaceSymbolProvider", yes()),
            ("completionProvider", map([("triggerCharacters", list(&["."])), ("resolveProvider", yes())])),
            ("signatureHelpProvider", map([("triggerCharacters", list(&["(", ","])), ("retriggerCharacters", list(&[")"]))])),
            ("codeActionProvider", map([("codeActionKinds", list(&["quickfix"]))])),
            ("semanticTokensProvider", map([("legend", map([("tokenTypes", list(&answers::COLOURS)), ("tokenModifiers", list(&["declaration"]))])), ("full", yes())])),
            ("renameProvider", map([("prepareProvider", yes())])),
        ]);
        let info = map([("name", "newbf".into()), ("version", env!("CARGO_PKG_VERSION").into())]);
        map([("capabilities", capabilities), ("serverInfo", info)])
    }

    /// What needs no answer.
    fn told(&mut self, method: &str, params: &Json) -> Result<(), String> {
        let doc = params.at("textDocument");
        let uri = || doc.at("uri").str().ok_or("no `uri`");
        match method {
            _ if !self.ready => {}
            "textDocument/didOpen" => {
                let src = doc.at("text").str().ok_or("no `text`")?.to_string();
                let name = self.store.open(uri()?, src, doc.at("version").clone());
                self.again(&name, true);
            }
            "textDocument/didChange" => {
                let name = self.store.name(uri()?);
                let done = self.store.change(&name, doc.at("version").clone(), params.at("contentChanges").list());
                self.again(&name, false);
                done?;
            }
            "textDocument/didSave" => {
                let name = self.store.name(uri()?);
                self.store.look_again();
                self.again(&name, true);
            }
            "textDocument/didClose" => {
                let uri = uri()?;
                let name = self.store.name(uri);
                let key = self.store.key(&name);
                self.store.close(&name);
                self.take_back(uri);
                if !self.store.is_open(&key) {
                    self.forget(&key);
                } else {
                    self.again_of(key, true);
                }
            }
            "workspace/didChangeWatchedFiles" => {
                self.store.look_again();
                for key in self.store.keys() {
                    self.again_of(key, true);
                }
            }
            "workspace/didChangeWorkspaceFolders" => {
                let of = |k: &str| params.at("event").at(k).list().iter().filter_map(|f| store::path_of(f.at("uri").str()?)).collect::<Vec<_>>();
                let gone = of("removed");
                self.folders.retain(|f| !gone.contains(f));
                self.folders.extend(of("added"));
            }
            "$/cancelRequest" => {
                // (What it was for is answered.)
                self.cancelled.lock().unwrap_or_else(PoisonError::into_inner).remove(&params.at("id").to_string());
            }
            _ => {}
        }
        Ok(())
    }

    /// The program of the file `name` is another: look at it when there is time.
    fn again(&mut self, name: &str, disc: bool) {
        if corlib::file(name).is_some() {
            return;
        }
        let key = self.store.key(name);
        self.again_of(key, disc);
    }

    fn again_of(&mut self, key: Key, disc: bool) {
        let now = Instant::now();
        // (One that takes long is looked at when the typing stops.)
        let long = self.took.get(&key).copied().unwrap_or_default();
        let wait = if disc { Duration::ZERO } else { SOON.max(long.min(LATER)) };
        // (What its `[Comptime]` methods write is known from when it was
        // opened; they run again when it is saved.)
        if let Some(c) = &self.checking
            && c.key == key
            && !c.run
        {
            self.checking = None;
        }
        let made = self.made.get(&key).copied().unwrap_or_default();
        let due = self.due.entry(key).or_default();
        due.look = Some(now + wait);
        let run = disc || due.whole.is_some_and(|w| w.1);
        let wait = if made > SHORT && !disc { LATER + made.min(5 * LATER) } else { wait };
        due.whole = Some((now + wait, run));
    }

    fn forget(&mut self, key: &Key) {
        self.due.remove(key);
        self.faults.remove(key);
        if self.checking.as_ref().is_some_and(|c| c.key == *key) {
            self.checking = None;
        }
        let uris: Vec<String> = self.published.iter().filter(|(_, (k, _))| k == key).map(|(u, _)| u.clone()).collect();
        uris.iter().for_each(|u| self.take_back(u));
        self.store.forget(key);
    }

    fn take_back(&mut self, uri: &str) {
        if self.published.remove(uri).is_some_and(|(_, l)| !l.at("diagnostics").list().is_empty()) {
            self.notice("textDocument/publishDiagnostics", map([("uri", uri.into()), ("diagnostics", Json::List(Vec::new()))]));
        }
    }

    /// When there is something to do.
    fn next(&self) -> Option<Instant> {
        let free = self.checking.is_none();
        self.due.values().flat_map(|d| [d.look, d.whole.filter(|_| free).map(|w| w.0)]).flatten().min()
    }

    fn work(&mut self) {
        let now = Instant::now();
        let free = self.checking.is_none();
        // (It is made while it is looked at.)
        let whole = self.due.iter().find(|(_, d)| free && d.whole.is_some_and(|w| w.0 <= now)).map(|(k, _)| k.clone());
        if let Some(key) = whole {
            return self.make(&key);
        }
        let look = self.due.iter().find(|(_, d)| d.look.is_some_and(|t| t <= now)).map(|(k, _)| k.clone());
        if let Some(key) = look {
            if let Some(d) = self.due.get_mut(&key) {
                d.look = None;
                if d.whole.is_none() {
                    self.due.remove(&key);
                }
            }
            // (A fault of ours in one program says nothing, and ends nothing.)
            let _ = catch_unwind(AssertUnwindSafe(|| {
                let snap = self.store.snap(&key);
                snap.reading();
                self.took.insert(key.clone(), now.elapsed());
                self.publish(&key, &snap);
            }));
        }
    }

    /// Start the check that makes the program.
    fn make(&mut self, key: &Key) {
        let Some((_, run)) = self.due.get_mut(key).and_then(|d| d.whole.take()) else { return };
        let snap = self.store.snap(key);
        if snap.files.iter().any(|f| f.deep.is_some()) {
            return;
        }
        self.turn += 1;
        let (tx, turn) = (self.tx.clone(), self.turn);
        let by = whole::start(snap.told(), run, move |found| {
            let _ = tx.send(Note::Checked(turn, found));
        });
        self.checking = by.map(|by| Checking { turn, key: key.clone(), snap, run, since: Instant::now(), by });
    }

    fn checked(&mut self, turn: u64, found: Option<whole::Found>) {
        if self.checking.as_ref().is_none_or(|c| c.turn != turn) {
            return;
        }
        let (Some(c), Some(found)) = (self.checking.take(), found) else { return };
        drop(c.by);
        self.made.insert(c.key.clone(), c.since.elapsed());
        let _ = catch_unwind(AssertUnwindSafe(|| {
            self.faults.entry(c.key.clone()).or_default().found(&c.snap, found, c.run);
            // (Where it changed since, that is looked at in a moment.)
            if self.due.get(&c.key).is_none_or(|d| d.look.is_none()) {
                let snap = self.store.snap(&c.key);
                self.publish(&c.key, &snap);
            }
        }));
    }

    /// Tell the editor what is wrong, where it has not been told.
    fn publish(&mut self, key: &Key, snap: &Snap) {
        let mut all = self.faults.entry(key.clone()).or_default().told(snap, &self.store);
        if let Some((file, why)) = self.store.fault(key) {
            let place = || map([("line", 0u32.into()), ("character", 0u32.into())]);
            let end = map([("line", 1u32.into()), ("character", 0u32.into())]);
            let one = map([("range", map([("start", place()), ("end", end)])), ("severity", 1u32.into()), ("source", "newbf".into()), ("message", why.as_str().into())]);
            all.insert(self.store.uri(&file.display().to_string()), vec![one].into());
        }
        // (Of what is no part of it any more.)
        let gone: Vec<String> = self.published.iter().filter(|(u, (k, _))| k == key && !all.contains_key(*u)).map(|(u, _)| u.clone()).collect();
        gone.iter().for_each(|u| self.take_back(u));
        let mut all: Vec<_> = all.into_iter().collect();
        all.sort_by(|a, b| a.0.cmp(&b.0));
        for (uri, list) in all {
            let version = self.store.docs.values().find(|d| d.uri == uri).map(|d| d.version.clone());
            let was = self.published.get(&uri).map(|(_, l)| l);
            let nothing = list.list().is_empty();
            if version.as_ref().is_none_or(Json::is_null) && was.map_or(nothing, |w| *w.at("diagnostics") == list) {
                continue;
            }
            let mut what = vec![("uri".to_string(), Json::from(uri.as_str()))];
            what.extend(version.filter(|v| !v.is_null()).map(|v| ("version".to_string(), v)));
            what.push(("diagnostics".to_string(), list));
            let what = Json::Map(what);
            if was != Some(&what) {
                self.notice("textDocument/publishDiagnostics", what.clone());
                self.published.insert(uri, (key.clone(), what));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages() {
        let text = "Content-Length: 4\r\nContent-Type: x\r\n\r\n\"é\"\r\ncontent-length:2\n\n{}Content-Length: 9\r\n\r\n{}";
        let mut r = BufReader::new(text.as_bytes());
        assert_eq!(message(&mut r).unwrap().as_deref(), Some("\"é\""));
        assert_eq!(message(&mut r).unwrap().as_deref(), Some("{}"));
        // (It ends before its end.)
        assert_eq!(message(&mut r).unwrap(), None);
    }
}
