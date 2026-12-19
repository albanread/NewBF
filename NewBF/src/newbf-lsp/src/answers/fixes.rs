//! The fixes that write what a program uses and has not, say which of two
//! types of one name is meant, and take away a `using` that nothing needs.

use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use newbf_sema::ask::{Symbol, Want, What, corlib, outline};

use super::{Here, types_in};
use crate::Server;
use crate::json::{Json, map};
use crate::store::Snap;

/// One fix: its title, and the edits of each file.
fn fix(title: String, edits: Vec<(String, Vec<Json>)>) -> Json {
    let changes = Json::Map(edits.into_iter().map(|(uri, e)| (uri, e.into())).collect());
    map([("title", title.into()), ("kind", "quickfix".into()), ("edit", map([("changes", changes)]))])
}

/// `lines`, each on a line of its own before the `}` at `end`, one step in.
fn before_end(src: &str, end: usize, lines: &[String]) -> (usize, usize, String) {
    let nl = if src.contains("\r\n") { "\r\n" } else { "\n" };
    let line = src[..end].rfind('\n').map_or(0, |i| i + 1);
    let before = &src[line..end];
    let alone = before.trim().is_empty();
    let start = &src[line..][..src[line..].len() - src[line..].trim_start_matches([' ', '\t']).len()];
    let step = if src.contains("\n\t") || !src.contains("\n    ") { "\t" } else { "    " };
    let mut text = String::new();
    if !alone {
        text += nl;
    }
    for l in lines {
        text += &format!("{start}{step}{l}{nl}");
    }
    if !alone {
        text += start;
    }
    let (from, to) = if alone { (line, line) } else { (line + before.trim_end().len(), end) };
    (from, to, text)
}

/// The type's name of the `new T(` or `scope T(` whose arguments `lo` is
/// in, on its line.
pub(super) fn made_at(src: &str, lo: u32) -> Option<(u32, u32)> {
    let line = src[..lo as usize].rfind('\n').map_or(0, |i| i + 1);
    let before = &src[line..lo as usize];
    let k = before.rfind("new ").into_iter().chain(before.rfind("scope ")).max()?;
    let from = line + k + before[k..].find(' ')? + 1;
    let name = src[from..].find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.')).map(|n| &src[from..from + n])?;
    let open = from + name.len();
    // (Its last part, of `new A.B(`.)
    let last = from + name.rfind('.').map_or(0, |d| d + 1);
    (src[open..].starts_with('(') && open < lo as usize && !src[open..lo as usize].contains(')')).then_some((last as u32, open as u32))
}

/// The namespace that what is at `lo` is declared in.
fn space_of(all: &[Symbol], lo: u32, of: &str) -> String {
    for s in all.iter().filter(|s| s.lo <= lo && lo < s.hi) {
        if s.what == What::Namespace {
            let path = if of.is_empty() { s.name.clone() } else { format!("{of}.{}", s.name) };
            return space_of(&s.inner, lo, &path);
        }
        return of.to_string();
    }
    of.to_string()
}

impl Server {
    /// What the editor was told is wrong over the bytes `lo..hi` of the file
    /// of `h`.
    fn wrong_at(&self, h: &Here, lo: u32, hi: u32) -> Vec<String> {
        let f = h.file();
        let Some((_, told)) = self.published.get(&self.store.uri(&f.text.name)) else { return Vec::new() };
        let (line, a) = f.lines.place(&f.text.src, lo);
        let (_, b) = f.lines.place(&f.text.src, hi);
        let over = |d: &&Json| {
            let (s, e) = (d.at("range").at("start"), d.at("range").at("end"));
            d.at("severity").num() == Some(1)
                && s.at("line").num() == Some(line)
                && s.at("character").num().is_some_and(|c| c <= b)
                && (e.at("line").num() != Some(line) || e.at("character").num().is_some_and(|c| c >= a))
        };
        told.at("diagnostics").list().iter().filter(over).filter_map(|d| d.at("message").str().map(str::to_string)).collect()
    }

    /// What the name at `lo..hi`, which is not there, would have to be: a
    /// field or a property, a method, a constructor, a case.
    pub(super) fn made(&self, h: &Here, lo: u32, hi: u32) -> Vec<Json> {
        let src = &h.file().text.src;
        // (Of `new T(…)` it is said at its arguments, where an editor may ask.)
        let (lo, hi) = made_at(src, lo).unwrap_or((lo, hi));
        let call = src[hi as usize..].starts_with('(').then(|| src[hi as usize..].find(')')).flatten();
        let to = call.map_or(hi, |c| hi + c as u32 + 1);
        let wrong = self.wrong_at(h, lo, to);
        let me = h.snap.ask(|p| p.number(h.file));
        let Some(w) = h.snap.ask(|p| p.wanted(me, lo)).filter(|_| !wrong.is_empty()) else { return Vec::new() };
        // (Of another mistake in its arguments, no constructor is made.)
        if w.kind == Want::Constructor && !wrong.iter().any(|m| m.contains("constructor")) {
            return Vec::new();
        }
        let Some(i) = (0..h.snap.files.len()).find(|&i| h.snap.ask(|p| p.number(i)) == w.owner.file) else { return Vec::new() };
        let f = &h.snap.files[i];
        let src = &f.text.src;
        let uri = self.store.uri(&f.text.name);
        let owner = &src[w.owner.lo as usize..w.owner.hi as usize];
        let n = &w.name;
        let st = if w.is_static { "static " } else { "" };
        let ty = |t: &Option<String>| t.clone().unwrap_or_else(|| "Object".into());
        let args = w.args.iter().map(|(t, a)| format!("{} {a}", ty(t))).collect::<Vec<_>>().join(", ");
        let one = |title: String, line: String| {
            let (from, to, text) = before_end(src, w.end as usize, &[line]);
            fix(title, vec![(uri.clone(), vec![map([("range", f.range(from as u32, to as u32)), ("newText", text.into())])])])
        };
        match w.kind {
            Want::Value => vec![
                one(format!("Make a field `{n}` in `{owner}`"), format!("public {st}{} {n};", ty(&w.ty))),
                one(format!("Make a property `{n}` in `{owner}`"), format!("public {st}{} {n} {{ get; set; }}", ty(&w.ty))),
            ],
            Want::Method => {
                let head = format!("public {st}{} {n}({args})", w.ty.as_deref().unwrap_or("void"));
                let body = if w.ty.is_some() { " => default;" } else { " { }" };
                vec![one(format!("Make a method `{n}` in `{owner}`"), format!("{head}{body}"))]
            }
            Want::Constructor => vec![one(format!("Make a constructor `{owner}({args})`"), format!("public this({args}) {{ }}"))],
            Want::Case => {
                let title = format!("Make a case `{n}` in `{owner}`");
                let body = &src[w.owner.hi as usize..w.end as usize];
                if body.contains("case ") {
                    return vec![one(title, format!("case {n};"))];
                }
                // `enum E { A, B }`: after the last, with a comma.
                let last = src[..w.end as usize].trim_end().len();
                let comma = if src[..last].ends_with([',', '{']) { "" } else { "," };
                let line = src[..w.end as usize].rfind('\n').map_or(0, |i| i + 1);
                let edits = if src[line..w.end as usize].trim().is_empty() && line > last {
                    let (from, to, text) = before_end(src, w.end as usize, std::slice::from_ref(n));
                    vec![map([("range", f.range(last as u32, last as u32)), ("newText", comma.into())]), map([("range", f.range(from as u32, to as u32)), ("newText", text.into())])]
                } else {
                    vec![map([("range", f.range(last as u32, last as u32)), ("newText", format!("{comma} {n}").into())])]
                };
                vec![fix(title, vec![(uri, edits)])]
            }
        }
    }

    /// A type's name that two namespaces that the file uses have: each of
    /// them written whole.
    pub(super) fn which(&self, h: &Here, lo: u32, hi: u32) -> Vec<Json> {
        let f = h.file();
        let src = &f.text.src;
        let word = &src[lo as usize..hi as usize];
        if src[..lo as usize].trim_end().ends_with('.') || self.wrong_at(h, lo, hi).is_empty() {
            return Vec::new();
        }
        let mut spaces: Vec<String> = Vec::new();
        for t in h.snap.files.iter().map(|f| &f.text).chain(corlib()) {
            if t.src.contains(word) {
                types_in(&outline(t), "", &mut |s, of| {
                    if s.name == word && !of.is_empty() && src.contains(&format!("using {of};")) && !spaces.iter().any(|s| s == of) {
                        spaces.push(of.to_string());
                    }
                });
            }
        }
        if spaces.len() < 2 {
            return Vec::new();
        }
        spaces.sort();
        let uri = self.store.uri(&f.text.name);
        let one = |s: &String| {
            let whole = format!("{s}.{word}");
            fix(format!("`{whole}`"), vec![(uri.clone(), vec![map([("range", f.range(lo, hi)), ("newText", whole.into())])])])
        };
        spaces.iter().map(one).collect()
    }

    /// The `using` of the line at `h`, where no name of the file is of its
    /// namespace and the program is made as well without it: its line taken
    /// away.
    pub(super) fn unneeded(&self, h: &Here) -> Option<Json> {
        let f = h.file();
        let src = &f.text.src;
        let at = h.at as usize;
        let from = src[..at].rfind('\n').map_or(0, |i| i + 1);
        let to = src[at..].find('\n').map_or(src.len(), |i| at + i + 1);
        let space = src[from..to].trim().strip_prefix("using ")?.strip_suffix(';')?.trim();
        if space.is_empty() || !space.split('.').all(|w| !w.is_empty() && w.chars().all(|c| c.is_alphanumeric() || c == '_')) {
            return None;
        }
        let read = h.snap.reading();
        let me = h.snap.ask(|p| p.number(h.file));
        // (Where something cannot be read, not every name is known.)
        if read.faults.iter().any(|x| x.file == me && !x.warning) {
            return None;
        }
        let mut outlines: HashMap<u32, Vec<Symbol>> = HashMap::new();
        // (A namespace's own name needs no `using`.)
        for r in read.names[h.file].iter().filter(|r| r.what != What::Namespace) {
            // (Nor does what is declared here.)
            let Some(at) = r.at.filter(|a| (a.file, a.lo) != (me, r.lo)) else { continue };
            let all = outlines.entry(at.file).or_insert_with(|| h.snap.ask(|p| p.file(at.file).map(outline)).unwrap_or_default());
            let of = space_of(all, at.lo, "");
            // (Most of NewBF's corlib is in no namespace, where Beef's is in
            // `System` or under it: which, it does not say.)
            let lib = (at.file as usize) < corlib().len() && of.is_empty() && r.what != What::Prim;
            if of == space || lib && (space == "System" || space.starts_with("System.")) {
                return None;
            }
        }
        let without = format!("{}{}", &src[..from], &src[to..]);
        let text = newbf_sema::ask::Text::read(f.text.name.clone(), without, f.text.unit.span.file.0);
        if !made_as_well(&h.snap, &h.snap.with(h.file, text)) {
            return None;
        }
        let edit = map([("range", f.range(from as u32, to as u32)), ("newText", "".into())]);
        Some(fix(format!("Take away `using {space};`: nothing here needs it"), vec![(self.store.uri(&f.text.name), vec![edit])]))
    }
}

/// Whether the check that makes the program finds no more mistakes in `new`
/// than in `old`; not where it does not say.
fn made_as_well(old: &Rc<Snap>, new: &Snap) -> bool {
    const WAIT: Duration = Duration::from_secs(8);
    let wrong = |s: &Snap| {
        let found = crate::whole::now(s.told(), WAIT).filter(|f| f.known)?;
        Some(found.mistakes.iter().filter(|m| !m.warning).count())
    };
    match (wrong(old), wrong(new)) {
        (Some(before), Some(after)) => after <= before,
        _ => false,
    }
}
