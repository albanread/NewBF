//! The texts and the programs that they are of.

use std::cell::OnceCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime};

use newbf_lexer::FileId;
use newbf_parser::names::{self, Names};
use newbf_sema::Workspace;
use newbf_sema::ask::{At, Program, Reading, Text, corlib};

use crate::json::{Json, map};
use crate::lines::Lines;
use crate::scan::too_deep;

/// A file as it was read.
pub struct File {
    pub text: Text,
    pub lines: Lines,
    /// Where it is too deep in brackets to be read: it is not.
    pub deep: Option<usize>,
}

impl File {
    pub fn read(name: &str, src: String, id: u32) -> File {
        let lines = Lines::of(&src);
        let deep = too_deep(&src);
        let mut text = Text::read(name.to_string(), if deep.is_some() { String::new() } else { src.clone() }, id);
        text.src = src;
        File { text, lines, deep }
    }

    pub fn range(&self, lo: u32, hi: u32) -> Json {
        range(&self.lines, &self.text.src, lo, hi)
    }

    pub fn byte(&self, position: &Json) -> u32 {
        byte(&self.lines, &self.text.src, position)
    }
}

pub fn range(lines: &Lines, src: &str, lo: u32, hi: u32) -> Json {
    let place = |at| {
        let (line, unit) = lines.place(src, at);
        map([("line", line.into()), ("character", unit.into())])
    };
    map([("start", place(lo)), ("end", place(hi))])
}

pub fn byte(lines: &Lines, src: &str, position: &Json) -> u32 {
    lines.byte(src, position.at("line").num().unwrap_or(0), position.at("character").num().unwrap_or(0))
}

/// A text that the editor has.
pub struct Doc {
    /// As the editor names it.
    pub uri: String,
    pub src: String,
    pub lines: Lines,
    pub version: Json,
    /// Another for each text that it had.
    turn: u64,
}

/// Which program.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Key {
    /// That of one file.
    Alone(String),
    /// That of the project, or the workspace, in a folder.
    In(PathBuf),
}

/// A program as it is now.
pub struct Snap {
    pub files: Vec<Rc<File>>,
    of: Vec<u16>,
    needs: Vec<Vec<u16>>,
    /// What `#if` knows in each project's files.
    names: Vec<Names>,
    reading: OnceCell<Reading>,
}

impl Snap {
    pub fn ask<T>(&self, f: impl FnOnce(&Program<'_>) -> T) -> T {
        let own: Vec<&Text> = self.files.iter().map(|f| &f.text).collect();
        f(&Program { own: &own, of: &self.of, needs: &self.needs })
    }

    /// Its names and faults.
    pub fn reading(&self) -> &Reading {
        self.reading.get_or_init(|| self.ask(|p| p.read()))
    }

    pub fn place(&self, name: &str) -> Option<usize> {
        self.files.iter().position(|f| f.text.name == name)
    }

    /// The same program with another text of one file.
    pub fn with(&self, i: usize, text: Text) -> Snap {
        let mut files = self.files.clone();
        let lines = Lines::of(&text.src);
        files[i] = Rc::new(File { text, lines, deep: None });
        Snap { files, of: self.of.clone(), needs: self.needs.clone(), names: self.names.clone(), reading: OnceCell::new() }
    }

    /// The own file of a place.
    pub fn own(&self, at: At) -> Option<usize> {
        (at.file as usize).checked_sub(corlib().len()).filter(|i| *i < self.files.len())
    }

    /// The files, for a check in another process.
    pub fn told(&self) -> Json {
        let files = self.files.iter().map(|f| vec![Json::from(f.text.name.as_str()), f.text.src.as_str().into()].into()).collect::<Vec<Json>>();
        let of = self.of.iter().map(|p| usize::from(*p).into()).collect::<Vec<Json>>();
        let needs = self.needs.iter().map(|n| n.iter().map(|p| usize::from(*p).into()).collect::<Vec<Json>>().into()).collect::<Vec<Json>>();
        let names = self.names.iter().map(|n| n.iter().map(Json::from).collect::<Vec<Json>>().into()).collect::<Vec<Json>>();
        map([("files", files.into()), ("of", of.into()), ("needs", needs.into()), ("names", names.into())])
    }
}

struct Prog {
    names: Vec<String>,
    of: Vec<u16>,
    needs: Vec<Vec<u16>>,
    defined: Vec<Names>,
    /// Why not all of it is there, and the file that says so.
    fault: Option<(PathBuf, String)>,
    /// When the disc was looked at.
    looked: Option<Instant>,
    snap: Option<Rc<Snap>>,
}

/// How long what is on the disc is taken to be as it was.
const STALE: Duration = Duration::from_secs(2);

/// What a file on the disc was when it was read.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Was {
    Doc(u64),
    Disc(Option<SystemTime>, u64),
}

#[derive(Default)]
pub struct Store {
    /// By the names of the files.
    pub docs: HashMap<String, Doc>,
    /// N49: each as `#if` left it with those names.
    files: HashMap<String, (Was, Names, Rc<File>)>,
    programs: HashMap<Key, Prog>,
    keys: HashMap<String, (Key, Instant)>,
    /// A folder, and how the editor calls it where that is another name.
    links: Vec<(PathBuf, PathBuf)>,
    /// Folders the editor says are a program each, every Beef file under it, as
    /// `newbf run FOLDER` takes one (its `initializationOptions.programs`).
    /// A project's BeefProj.toml says more, and is taken first.
    pub programs_in: Vec<PathBuf>,
    turns: u64,
    ids: u32,
}

impl Store {
    /// The name that the file of `uri` has here: its path, with no links in it.
    pub fn name(&self, uri: &str) -> String {
        match path_of(uri) {
            Some(p) => real(&p).display().to_string(),
            None => uri.to_string(),
        }
    }

    /// How the editor names the file `name`.
    pub fn uri(&self, name: &str) -> String {
        if let Some(d) = self.docs.get(name) {
            return d.uri.clone();
        }
        let path = Path::new(name);
        if !path.is_absolute() {
            return name.to_string();
        }
        let link = self.links.iter().filter(|(to, _)| path.starts_with(to)).max_by_key(|(to, _)| to.components().count());
        match link.and_then(|(to, from)| Some(from.join(path.strip_prefix(to).ok()?))) {
            Some(p) => uri_of(&p),
            None => uri_of(path),
        }
    }

    pub fn open(&mut self, uri: &str, src: String, version: Json) -> String {
        let name = self.name(uri);
        if let Some(given) = path_of(uri) {
            self.link(&given, Path::new(&name));
        }
        self.turns += 1;
        let lines = Lines::of(&src);
        self.docs.insert(name.clone(), Doc { uri: uri.to_string(), src, lines, version, turn: self.turns });
        self.keys.remove(&name);
        self.look_again();
        name
    }

    /// The folder in which `given` and `real` differ.
    fn link(&mut self, given: &Path, real: &Path) {
        let (mut a, mut b) = (given, real);
        while a.file_name().is_some() && a.file_name() == b.file_name() {
            match (a.parent(), b.parent()) {
                (Some(x), Some(y)) => (a, b) = (x, y),
                _ => break,
            }
        }
        if a != b && !self.links.iter().any(|(to, _)| to == b) {
            self.links.push((b.to_path_buf(), a.to_path_buf()));
        }
    }

    /// The changes of one notice, in their order.
    pub fn change(&mut self, name: &str, version: Json, changes: &[Json]) -> Result<(), String> {
        let d = self.docs.get_mut(name).ok_or_else(|| format!("{name} is not open"))?;
        for c in changes {
            let text = c.at("text").str().ok_or("a change without a text")?;
            if c.at("range").is_null() {
                d.src = text.to_string();
            } else {
                let a = byte(&d.lines, &d.src, c.at("range").at("start")) as usize;
                let b = byte(&d.lines, &d.src, c.at("range").at("end")) as usize;
                d.src.replace_range(a.min(b)..a.max(b), text);
            }
            d.lines = Lines::of(&d.src);
        }
        self.turns += 1;
        d.turn = self.turns;
        d.version = version;
        Ok(())
    }

    pub fn close(&mut self, name: &str) {
        self.docs.remove(name);
        self.keys.remove(name);
        self.look_again();
    }

    /// Something on the disc may be another.
    pub fn look_again(&mut self) {
        self.keys.clear();
        self.programs.values_mut().for_each(|p| p.looked = None);
    }

    /// The program that `name` is in.
    pub fn key(&mut self, name: &str) -> Key {
        if let Some((k, at)) = self.keys.get(name)
            && at.elapsed() < STALE
        {
            return k.clone();
        }
        let key = self.find_key(name);
        self.keys.insert(name.to_string(), (key.clone(), Instant::now()));
        key
    }

    fn find_key(&mut self, name: &str) -> Key {
        let path = Path::new(name);
        let alone = Key::Alone(name.to_string());
        let Some(project) = Workspace::around(path) else {
            // In a folder that the editor said is a program, that program.
            let Some(folder) = self.programs_in.iter().filter(|f| path.starts_with(f)).max_by_key(|f| f.as_os_str().len()).cloned() else { return alone };
            let key = Key::In(folder);
            self.look(&key);
            return if self.programs.get(&key).is_some_and(|p| p.names.iter().any(|n| n == name)) { key } else { alone };
        };
        // What starts in the workspace, if the file is a part of that.
        if let Some(space) = Workspace::space_above(path) {
            let key = Key::In(space);
            self.look(&key);
            if self.programs.get(&key).is_some_and(|p| p.fault.is_none() && p.names.iter().any(|n| n == name)) {
                return key;
            }
            if !self.programs.get(&key).is_some_and(|p| p.snap.is_some()) {
                self.programs.remove(&key);
            }
        }
        let key = Key::In(project);
        self.look(&key);
        if self.programs.get(&key).is_some_and(|p| p.names.iter().any(|n| n == name)) { key } else { alone }
    }

    /// See which files a program has, if that was not done just now.
    fn look(&mut self, key: &Key) {
        if self.programs.get(key).is_some_and(|p| p.looked.is_some_and(|t| t.elapsed() < STALE)) {
            return;
        }
        let mut now = Prog { names: Vec::new(), of: Vec::new(), needs: vec![Vec::new(), Vec::new()], defined: Vec::new(), fault: None, looked: Some(Instant::now()), snap: None };
        match key {
            Key::Alone(n) => {
                now.names.push(n.clone());
                now.of.push(1);
            }
            Key::In(dir) => {
                let name = |p: &PathBuf| real(p).display().to_string();
                match Workspace::of(dir) {
                    Ok(Some(w)) => {
                        now.names = w.files.iter().map(name).collect();
                        now.of = w.of;
                        now.needs = w.needs;
                        now.defined = w.names;
                    }
                    Ok(None) if self.programs_in.contains(dir) => {
                        let mut files = Vec::new();
                        newbf_sema::bf_files(dir, &mut files);
                        now.names = files.iter().map(name).collect();
                        now.of = vec![1; now.names.len()];
                    }
                    Ok(None) => {}
                    Err(why) => {
                        // Its own files can be read all the same.
                        let src = dir.join("src");
                        let mut files = Vec::new();
                        newbf_sema::bf_files(if src.is_dir() { &src } else { dir }, &mut files);
                        now.names = files.iter().map(name).collect();
                        now.of = vec![1; now.names.len()];
                        let toml = ["BeefProj.toml", "BeefProj.toml,fff", "BeefSpace.toml", "BeefSpace.toml,fff"].map(|n| dir.join(n));
                        let toml = toml.into_iter().find(|p| p.is_file()).unwrap_or_else(|| dir.clone());
                        now.fault = Some((toml, why));
                    }
                }
                // A file that the editor has and the disc not yet.
                let src = dir.join("src");
                let src = real(if src.is_dir() { &src } else { dir });
                let mut new: Vec<&String> = self.docs.keys().filter(|n| Path::new(n).starts_with(&src) && !now.names.contains(n) && !Path::new(n).exists() && newbf_sema::is_beef(n)).collect();
                new.sort();
                let of = now.names.iter().position(|n| Path::new(n).starts_with(&src)).map_or(1, |i| now.of[i]);
                for n in new {
                    now.names.push(n.clone());
                    now.of.push(of);
                }
            }
        }
        // (Those on the disc are read again only if they are others now.)
        for n in &now.names {
            if !self.docs.contains_key(n)
                && let Some((was, ..)) = self.files.get(n)
                && *was != on_disc(n)
            {
                self.files.remove(n);
            }
        }
        // (Where nobody says what a project's are.)
        let usual = Names::of_build(&names::build());
        now.defined.resize(now.needs.len().max(now.defined.len()), usual);
        if let Some(old) = self.programs.remove(key) {
            now.snap = old.snap;
        }
        self.programs.insert(key.clone(), now);
    }

    /// The program as it is now.
    pub fn snap(&mut self, key: &Key) -> Rc<Snap> {
        self.look(key);
        let names: Vec<(String, Names)> =
            self.programs.get(key).map_or(Vec::new(), |p| p.names.iter().zip(&p.of).map(|(n, of)| (n.clone(), p.defined[usize::from(*of)].clone())).collect());
        let files: Vec<Rc<File>> = names.into_iter().map(|(n, defined)| self.file(&n, defined)).collect();
        let Some(p) = self.programs.get_mut(key) else { unreachable!("it was looked at") };
        if let Some(s) = &p.snap
            && s.files.len() == files.len()
            && s.files.iter().zip(&files).all(|(a, b)| Rc::ptr_eq(a, b))
            && s.of == p.of
            && s.needs == p.needs
            && s.names == p.defined
        {
            return s.clone();
        }
        let snap = Rc::new(Snap { files, of: p.of.clone(), needs: p.needs.clone(), names: p.defined.clone(), reading: OnceCell::new() });
        p.snap = Some(snap.clone());
        snap
    }

    /// What is wrong with the files that say what the program is.
    pub fn fault(&self, key: &Key) -> Option<&(PathBuf, String)> {
        self.programs.get(key)?.fault.as_ref()
    }

    /// The programs that were asked about.
    pub fn keys(&self) -> Vec<Key> {
        self.programs.iter().filter(|(_, p)| p.snap.is_some()).map(|(k, _)| k.clone()).collect()
    }

    /// Whether the editor has a file of it.
    pub fn is_open(&self, key: &Key) -> bool {
        self.programs.get(key).is_some_and(|p| p.names.iter().any(|n| self.docs.contains_key(n)))
    }

    pub fn forget(&mut self, key: &Key) {
        self.programs.remove(key);
    }

    fn file(&mut self, name: &str, defined: Names) -> Rc<File> {
        let doc = self.docs.get(name);
        // (It may be read again, by its number, for what is asked of it.)
        if let Some((.., f)) = self.files.get(name) {
            names::set_names_of(f.text.unit.span.file, defined.clone());
        }
        if let Some((was, had, f)) = self.files.get(name)
            && *had == defined
        {
            let same = match (doc, was) {
                (Some(d), Was::Doc(t)) => d.turn == *t,
                (None, Was::Disc(..)) => true,
                _ => false,
            };
            if same {
                return f.clone();
            }
        }
        let (was, src) = match doc {
            Some(d) => (Was::Doc(d.turn), d.src.clone()),
            None => (on_disc(name), std::fs::read(name).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()),
        };
        // (A number of its own for each file, below those of the corlib.)
        let id = match self.files.get(name) {
            Some((.., f)) => f.text.unit.span.file.0,
            None => {
                if self.ids >= 8999 {
                    self.files.clear();
                    self.programs.values_mut().for_each(|p| p.snap = None);
                    self.ids = 0;
                }
                self.ids += 1;
                self.ids
            }
        };
        names::set_names_of(FileId(id), defined.clone());
        let f = Rc::new(File::read(name, src, id));
        self.files.insert(name.to_string(), (was, defined, f.clone()));
        f
    }
}

fn on_disc(name: &str) -> Was {
    let m = std::fs::metadata(name).ok();
    Was::Disc(m.as_ref().and_then(|m| m.modified().ok()), m.map_or(0, |m| m.len()))
}

/// The path without links; of a file that is not there its folder's.
pub fn real(p: &Path) -> PathBuf {
    let there = |p: &Path| p.canonicalize().map(plain);
    if let Ok(r) = there(p) {
        return r;
    }
    match (p.parent(), p.file_name()) {
        (Some(d), Some(n)) if !d.as_os_str().is_empty() => real(d).join(n),
        _ => p.to_path_buf(),
    }
}

/// Windows writes `\\?\C:\…` for `C:\…`.
fn plain(p: PathBuf) -> PathBuf {
    match p.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(s) if s.as_bytes().get(1) == Some(&b':') => PathBuf::from(s),
        _ => p,
    }
}

/// The path that a `file:` URI names.
pub fn path_of(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file:")?;
    let rest = match rest.strip_prefix("//") {
        Some(r) => &r[r.find('/')?..],
        None => rest,
    };
    let b = rest.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let code = rest.get(i + 1..i + 3).filter(|_| b[i] == b'%').and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(code.unwrap_or(b[i]));
        i += if code.is_some() { 3 } else { 1 };
    }
    let path = String::from_utf8(out).ok()?;
    // (`/C:/…`)
    let drive = path.as_bytes().get(2) == Some(&b':') && path.as_bytes()[1].is_ascii_alphabetic();
    Some(PathBuf::from(if drive && cfg!(windows) { &path[1..] } else { &path }))
}

/// The `file:` URI of a path.
pub fn uri_of(p: &Path) -> String {
    let mut out = String::from("file://");
    let text = p.to_string_lossy();
    let text = if cfg!(windows) { text.replace('\\', "/") } else { text.into_owned() };
    if !text.starts_with('/') {
        out.push('/');
    }
    for c in text.bytes() {
        if c.is_ascii_alphanumeric() || matches!(c, b'/' | b'-' | b'.' | b'_' | b'~') {
            out.push(c as char);
        } else {
            out.push_str(&format!("%{c:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uris() {
        assert_eq!(path_of("file:///a%20b/%C3%A9.bf"), Some(PathBuf::from("/a b/é.bf")));
        assert_eq!(path_of("file://host/a"), Some(PathBuf::from("/a")));
        assert_eq!(path_of("file:/a%zz"), Some(PathBuf::from("/a%zz")));
        assert_eq!(path_of("untitled:One"), None);
        if cfg!(unix) {
            assert_eq!(uri_of(Path::new("/a b/é,a8d")), "file:///a%20b/%C3%A9%2Ca8d");
        }
    }

    #[test]
    fn a_change_in_the_middle() {
        let mut s = Store::default();
        let n = s.open("untitled:A", "é😀\r\nab\r\n".into(), Json::Null);
        let at = |l: usize, c: usize| map([("line", l.into()), ("character", c.into())]);
        let c = |a, b, t: &str| map([("range", map([("start", a), ("end", b)])), ("text", t.into())]);
        s.change(&n, Json::Null, &[c(at(0, 1), at(0, 3), "x"), c(at(1, 1), at(2, 0), "\n\n"), c(at(0, 2), at(0, 2), "!")]).unwrap();
        assert_eq!(s.docs[&n].src, "éx!\r\na\n\n");
        s.change(&n, Json::Null, &[map([("text", "new".into())])]).unwrap();
        assert_eq!(s.docs[&n].src, "new");
        assert!(s.change("untitled:B", Json::Null, &[]).is_err());
    }
}
