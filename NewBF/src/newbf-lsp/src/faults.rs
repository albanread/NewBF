//! What is wrong with a program, and what the editor was told of it.
//!
//! The checker says most of it, and at once. A check that makes the program
//! (`whole.rs`) says the rest later, and of which mistakes the checker is
//! wrong because a `[Comptime]` method writes what it misses. Until it says so
//! again, what it said stays where the line it was said of stays.

use std::collections::{HashMap, HashSet};

use newbf_sema::ask::corlib;

use crate::json::{Json, map};
use crate::store::{File, Snap, Store};
use crate::whole::Found;

#[derive(Clone, PartialEq, Debug)]
struct Fault {
    file: String,
    lo: u32,
    message: String,
    warning: bool,
}

/// One of the check that makes the program.
struct Late {
    fault: Fault,
    /// The line it is of, its text without the blanks, and the place in that.
    line: usize,
    text: String,
    column: usize,
}

/// What is known of one program.
#[derive(Default)]
pub struct Faults {
    late: Vec<Late>,
    /// What the checker says wrongly: the file and the message.
    denied: HashSet<(String, String)>,
    /// The program has parts that its own methods write, and they have not.
    waits: bool,
    asked: bool,
}

fn line_of(src: &str, lo: usize) -> (usize, &str) {
    let lo = lo.min(src.len());
    let from = src[..lo].rfind('\n').map_or(0, |i| i + 1);
    (src[..from].matches('\n').count(), src[from..].lines().next().unwrap_or(""))
}

fn start_of(src: &str, line: usize) -> Option<usize> {
    if line == 0 { Some(0) } else { src.match_indices('\n').nth(line - 1).map(|(i, _)| i + 1) }
}

/// What the checker says.
fn quick(s: &Snap) -> Vec<(Fault, bool)> {
    let first = corlib().len();
    let own = s.reading().faults.iter().filter_map(|f| {
        let name = s.files.get((f.file as usize).checked_sub(first)?)?.text.name.clone();
        Some((Fault { file: name, lo: f.lo, message: f.message.clone(), warning: f.warning }, f.memory))
    });
    let deep = s.files.iter().filter_map(|f| {
        let lo = f.deep? as u32;
        Some((Fault { file: f.text.name.clone(), lo, message: "this is too deep in brackets to be read".into(), warning: false }, true))
    });
    own.chain(deep).collect()
}

/// Whether some method of it may write a part of it.
fn makes(s: &Snap) -> bool {
    let words = ["Comptime", "Compiler.", "IOnTypeInit", "IOnTypeDone", "IOnFieldInit", "IOnMethodInit"];
    s.files.iter().any(|f| words.iter().any(|w| f.text.src.contains(w)))
}

impl Faults {
    /// The check of `s` that makes it is at its end.
    pub fn found(&mut self, s: &Snap, found: Found, run: bool) {
        self.waits = false;
        if !found.known && !run {
            return;
        }
        let own = quick(s);
        let late: Vec<Fault> = found
            .mistakes
            .into_iter()
            .filter_map(|m| {
                let src = &s.files[s.place(&m.file)?].text.src;
                let lo = (start_of(src, m.line.saturating_sub(1))? + m.column.saturating_sub(1)).min(src.len());
                Some(Fault { file: m.file, lo: lo as u32, message: m.message, warning: m.warning })
            })
            .collect();
        if found.known {
            let said: HashSet<(&str, &str)> = late.iter().map(|f| (f.file.as_str(), f.message.as_str())).collect();
            let wrong = own.iter().filter(|(f, memory)| !memory && !said.contains(&(f.file.as_str(), f.message.as_str())));
            self.denied = wrong.map(|(f, _)| (f.file.clone(), f.message.clone())).collect();
        }
        let new = late.into_iter().filter(|l| !own.iter().any(|(o, _)| o.file == l.file && o.lo == l.lo && o.message == l.message));
        self.late = new
            .filter_map(|fault| {
                let src = &s.files[s.place(&fault.file)?].text.src;
                let (line, text) = line_of(src, fault.lo as usize);
                let from = start_of(src, line)? + blanks(text);
                Some(Late { line, text: text.trim().to_string(), column: (fault.lo as usize).saturating_sub(from), fault })
            })
            .collect();
    }

    /// All that is to be told of `s` now.
    fn now(&mut self, s: &Snap) -> Vec<Fault> {
        // (What its methods write is not there before they ran once.)
        if !self.asked {
            self.asked = true;
            self.waits = makes(s);
        }
        let broken: HashSet<&str> = s.files.iter().filter(|f| !f.text.unread.is_empty()).map(|f| f.text.name.as_str()).collect();
        let mut out: Vec<Fault> = quick(s)
            .into_iter()
            .filter(|(f, memory)| *memory || !self.denied.contains(&(f.file.clone(), f.message.clone())))
            .filter(|(f, memory)| *memory || !self.waits || broken.contains(f.file.as_str()))
            .map(|(f, _)| f)
            .collect();
        for l in &self.late {
            let Some(i) = s.place(&l.fault.file) else { continue };
            let src = &s.files[i].text.src;
            // The nearest line with the same text.
            let same = src.split('\n').enumerate().filter(|(_, t)| t.trim() == l.text).map(|(n, _)| n).min_by_key(|n| n.abs_diff(l.line));
            let Some(from) = same.and_then(|n| start_of(src, n)) else { continue };
            let f = Fault { lo: (from + blanks(&src[from..]) + l.column).min(src.len()) as u32, ..l.fault.clone() };
            let taken = out.iter().any(|o| o.file == f.file && o.lo == f.lo && (o.message == f.message || !o.warning));
            if !taken {
                out.push(f);
            }
        }
        out
    }

    /// What the editor is told of each file: its name there, and the list.
    pub fn told(&mut self, s: &Snap, store: &Store) -> HashMap<String, Json> {
        let mut out: HashMap<String, Vec<Json>> = s.files.iter().map(|f| (store.uri(&f.text.name), Vec::new())).collect();
        for f in self.now(s) {
            let Some(i) = s.place(&f.file) else { continue };
            let file = &s.files[i];
            let (lo, hi) = token(file, f.lo);
            let severity = if f.warning { 2u32 } else { 1 };
            if let Some(l) = out.get_mut(&store.uri(&f.file)) {
                l.push(map([("range", file.range(lo, hi)), ("severity", severity.into()), ("source", "newbf".into()), ("message", f.message.into())]));
            }
        }
        out.into_iter().map(|(uri, l)| (uri, l.into())).collect()
    }
}

fn blanks(line: &str) -> usize {
    line.len() - line.trim_start_matches([' ', '\t']).len()
}

/// The word, the string or the sign at `lo`; where nothing is after it, the
/// character before.
fn token(f: &File, lo: u32) -> (u32, u32) {
    let src = &f.text.src;
    let mut lo = (lo as usize).min(src.len());
    while !src.is_char_boundary(lo) {
        lo -= 1;
    }
    let line = src[lo..].lines().next().unwrap_or("");
    let first = newbf_lexer::lex(line, newbf_lexer::FileId(0)).into_iter().find(|t| t.span.hi > 0);
    match first {
        Some(t) if !line.trim().is_empty() && !line.starts_with([' ', '\t']) => (lo as u32, lo as u32 + t.span.hi),
        _ => {
            let before = src[..lo].chars().next_back().filter(|c| !matches!(c, '\n' | '\r')).map_or(0, char::len_utf8);
            ((lo - before) as u32, lo as u32)
        }
    }
}
