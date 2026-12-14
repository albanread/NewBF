//! The declarations that have one name between them, and what it takes to
//! give them another.

use newbf_lexer::{FileId, Keyword, TokenKind, lex};
use newbf_parser::{Member, Modifier, Param, TypeKind};

use super::saw::named_member;
use super::{At, Log, Program, Reading, Ref, Text, What, corlib, is_word};
use crate::check::ty::{Index, Mem, Ty, has, modifiers};
use crate::fxmap::{HashMap, HashSet};

/// A piece of an own file, and what is to stand there.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Change {
    pub file: usize,
    pub lo: u32,
    pub hi: u32,
    pub text: String,
}

/// Every declaration of the member at `at`: what it overrides, what overrides
/// it, what it is for an interface. `None`: one of them is the corlib's.
fn family<'a>(ix: &Index<'a>, at: At) -> Option<Vec<At>> {
    let first = corlib().len() as u32;
    let Some(src): Option<&'a str> = ix.files.get(at.file as usize).map(|f| f.src) else { return Some(vec![at]) };
    let n = &src[at.lo as usize..at.hi as usize];
    // All that is declared with the name.
    let mut all: Vec<(At, Mem<'a>)> = Vec::new();
    for (owner, d) in ix.decls.iter().enumerate() {
        for &part in &d.parts {
            let src = ix.src(part.file);
            for m in &part.td.members {
                let Some((s, what)) = named_member(m) else { continue };
                if s.text(src) == n
                    && matches!(what, What::Method | What::Property)
                    && let Some(a) = ix.at_of(part.file, s.text(src))
                {
                    all.push((a, Mem { m, owner, part, map: Vec::new() }));
                }
            }
        }
    }
    let Some(me) = all.iter().position(|(a, _)| *a == at) else { return Some(vec![at]) };
    let mut group: Vec<usize> = (0..all.len()).collect();
    fn root(g: &[usize], mut i: usize) -> usize {
        while g[i] != i {
            i = g[i];
        }
        i
    }
    for t in 0..ix.decls.len() {
        // (Its interfaces too, and theirs.)
        let mut of = vec![t];
        of.extend(ix.corlib("Object").filter(|o| *o != t));
        let mut k = 0;
        while k < of.len() && of.len() < 200 {
            for b in ix.bases(of[k]).into_iter().flatten() {
                if let Ty::Named(b, _) = b
                    && !of.contains(&b)
                {
                    of.push(b);
                }
            }
            k += 1;
        }
        let mine: Vec<usize> = (0..all.len()).filter(|&i| of.contains(&all[i].1.owner)).collect();
        for (k, &a) in mine.iter().enumerate() {
            for &b in &mine[k + 1..] {
                let (x, y) = (&all[a].1, &all[b].1);
                let face = |m: &Mem<'_>| ix.decls[m.owner].is(TypeKind::Interface);
                let over = |m: &Mem<'_>| has(modifiers(m.m), Modifier::Override);
                // (Two that only their `where` tells apart are called by one name.)
                if (face(x) || face(y) || over(x) || over(y) || x.owner == y.owner) && alike(ix, x, y) {
                    let (p, q) = (root(&group, a), root(&group, b));
                    group[p.max(q)] = p.min(q);
                }
            }
        }
    }
    let mine = root(&group, me);
    let out: Vec<At> = (0..all.len()).filter(|&i| root(&group, i) == mine).map(|i| all[i].0).collect();
    out.iter().all(|a| a.file >= first).then_some(out)
}

/// Whether two members take the same, as far as that is known.
fn alike<'a>(ix: &Index<'a>, a: &Mem<'a>, b: &Mem<'a>) -> bool {
    fn params<'a>(m: &'a Member) -> Option<&'a [Param]> {
        match m {
            Member::Method { params, .. } => Some(params),
            Member::Property { index_params, .. } => Some(index_params),
            _ => None,
        }
    }
    let (Some(p), Some(q)) = (params(a.m), params(b.m)) else { return false };
    if p.len() != q.len() || matches!(a.m, Member::Method { .. }) != matches!(b.m, Member::Method { .. }) {
        return false;
    }
    let ty = |m: &Mem<'a>, i: usize| -> Ty {
        let mut at = ix.place_in(m.owner, m.part);
        let src = ix.src(m.part.file);
        if let Member::Method { generic_params, .. } = m.m {
            at.gps.extend(generic_params.iter().map(|g| g.name.text(src)));
        }
        ix.ty(&params(m.m).expect("has them")[i].ty, &at)
    };
    // (What a type parameter stands for is another in each.)
    let open = |m: &Mem<'a>, t: &Ty| {
        let src = ix.src(m.part.file);
        let own: Vec<&str> = match m.m {
            Member::Method { generic_params, .. } => generic_params.iter().map(|g| g.name.text(src)).collect(),
            _ => Vec::new(),
        };
        t.is_open() || own.iter().chain(&ix.decls[m.owner].gps).any(|g| t.names(g))
    };
    (0..p.len()).all(|i| {
        let (x, y) = (ty(a, i), ty(b, i));
        open(a, &x) || open(b, &y) || x == y
    })
}

impl<'t> Program<'t> {
    /// The declarations that have one name with the one at `at`, if none of
    /// them is the corlib's.
    pub fn family(&self, at: At) -> Option<Vec<At>> {
        family(&self.index(Log::default()), at)
    }

    /// The name at the byte `lo` of the own file `file`, and why it can have
    /// no other, if it cannot.
    pub fn may_rename(&self, read: &Reading, file: usize, lo: u32) -> Result<(u32, u32), String> {
        let not = || "there is no name here that can be changed".to_string();
        let (lo, hi) = super::word_at(&self.own[file].src, lo).ok_or_else(not)?;
        let word = &self.own[file].src[lo as usize..hi as usize];
        let r = read.names[file].iter().find(|r| r.lo <= lo && hi <= r.hi).ok_or_else(|| match Keyword::from_ident(word) {
            Some(_) => format!("`{word}` is a word of the language"),
            None => not(),
        })?;
        if matches!(r.what, What::Constructor | What::Keyword) || matches!(word, "Self" | "this" | "operator") {
            return Err(format!("`{word}` is a word of the language"));
        }
        if let What::Namespace = r.what {
            return Err("a namespace is in many files: its name is changed by hand".into());
        }
        let Some(at) = r.at else { return Err(format!("`{word}` is the compiler's own name")) };
        if (at.file as usize) < corlib().len() {
            return Err(format!("`{word}` is declared in the corlib"));
        }
        Ok((lo, hi))
    }

    /// What is to be written where, for the name at the byte `lo` of the own
    /// file `file` to be `new`; or why it cannot be.
    pub fn rename(&self, read: &Reading, file: usize, lo: u32, new: &str) -> Result<Vec<Change>, String> {
        if new.is_empty() || !new.chars().all(is_word) || new.starts_with(|c: char| c.is_ascii_digit()) {
            return Err(format!("`{new}` is not a name"));
        }
        if Keyword::from_ident(new).is_some() || matches!(new, "Self" | "value" | "_" | "var" | "let" | "this" | "base") {
            return Err(format!("`{new}` is a word of the language"));
        }
        let (lo, hi) = self.may_rename(read, file, lo)?;
        if let Some((i, t)) = self.own.iter().enumerate().find(|(_, t)| !t.unread.is_empty()) {
            let line = t.src[..(t.unread[0].span.lo as usize).min(t.src.len())].matches('\n').count() + 1;
            let _ = i;
            return Err(format!("{}:{line} cannot be read: what is named there is not known", short(&t.name)));
        }
        let r = read.names[file].iter().find(|r| r.lo <= lo && hi <= r.hi).expect("just found");
        let at = r.at.expect("just found");
        let old_at = &self.file(at.file).expect("a file of it").src[at.lo as usize..at.hi as usize];
        let old = old_at.trim_start_matches('@').to_string();
        if old == new {
            return Ok(Vec::new());
        }
        let in_text = self.file(at.file).map_or("", |t| &t.src);
        let head = &in_text[..at.lo as usize];
        let head = &head[head.rfind([';', '{', '}']).map_or(0, |i| i + 1)..];
        if r.what == What::Method && head.split(|c| !is_word(c)).any(|w| w == "extern") && !head.contains("LinkName(\"") {
            return Err(format!("`{old}` is how it is called outside of the program: `[LinkName(\"{old}\")]` says that apart from the name"));
        }
        if matches!(old.as_str(), "GetEnumerator" | "GetNext" | "MoveNext" | "Current" | "AllocObject") && matches!(r.what, What::Method | What::Property) {
            return Err(format!("`{old}` is what the language calls by this name"));
        }
        let begins = |s: &super::Symbol| s.name == "Program" && s.inner.iter().any(|i| i.name == "Main");
        if old == "Main" && r.what == What::Method && in_text.contains("class Program") || old == "Program" && super::is_type(r.what) && self.own.iter().any(|t| super::outline(t).iter().any(begins)) {
            return Err("the program begins at `Program.Main`".into());
        }
        let Some(family) = self.family(at) else {
            return Err(format!("`{old}` is also what the corlib declares: it overrides a method there, or is there for an interface"));
        };
        let mut changes: Vec<Change> = Vec::new();
        for (i, names) in read.names.iter().enumerate() {
            let src = &self.own[i].src;
            for r in names {
                if !r.at.is_some_and(|a| family.contains(&a)) {
                    continue;
                }
                // (`Self`, and `[Name]` of a `NameAttribute`, have it not.)
                let here = src[r.lo as usize..r.hi as usize].trim_start_matches('@');
                let text = if here == old {
                    new.to_string()
                } else if old.strip_suffix("Attribute") == Some(here) && matches!(r.what, What::Class | What::Struct) {
                    new.strip_suffix("Attribute").unwrap_or(new).to_string()
                } else {
                    continue;
                };
                changes.push(Change { file: i, lo: r.hi - here.len() as u32, hi: r.hi, text });
            }
        }
        self.unknown_names(read, &old, &mut changes)?;
        changes.sort_by_key(|c| (c.file, c.lo));
        changes.dedup();
        self.means_the_same(read, &changes, new)?;
        Ok(changes)
    }

    /// A name of which nothing is known has the new one too, where nothing
    /// else of that name is declared; where there is, nobody can say.
    fn unknown_names(&self, read: &Reading, old: &str, changes: &mut Vec<Change>) -> Result<(), String> {
        let mut others = false;
        for (i, names) in read.names.iter().enumerate() {
            let own = |r: &Ref| r.at == Some(At { file: self.number(i), lo: r.lo, hi: r.hi });
            others |= names.iter().any(|r| own(r) && self.own[i].src[r.lo as usize..r.hi as usize] == *old && !changes.iter().any(|c| c.file == i && c.hi == r.hi));
        }
        others |= corlib().iter().any(|t| t.src.match_indices(old).any(|(at, _)| super::word_at(&t.src, at as u32).is_some_and(|w| w.1 - w.0 == old.len() as u32)));
        for (i, names) in read.names.iter().enumerate() {
            let src = &self.own[i].src;
            if !src.contains(old) {
                continue;
            }
            let known: HashMap<u32, bool> = names.iter().map(|r| (r.lo, r.guess)).collect();
            let mut before = "";
            for t in lex(src, FileId(0)) {
                let text = &src[t.span.lo as usize..t.span.hi as usize];
                // (What is not a member is found, or is no name.)
                let guessed = known.get(&t.span.lo).copied();
                if matches!(t.kind, TokenKind::Ident) && text == old && matches!(before, "." | "->" | "?.") && guessed.is_none_or(|g| g) {
                    let had = changes.iter().any(|c| c.file == i && c.lo == t.span.lo);
                    if others {
                        let line = src[..t.span.lo as usize].matches('\n').count() + 1;
                        if guessed.is_none() {
                            return Err(format!("it is not known which `{old}` is meant at {}:{line}", short(&self.own[i].name)));
                        }
                    } else if !had {
                        changes.push(Change { file: i, lo: t.span.lo, hi: t.span.hi, text: String::new() });
                    }
                }
                if !t.kind.is_trivia() {
                    before = text;
                }
            }
        }
        // (They are called as the others are now.)
        let new = changes.iter().find(|c| !c.text.is_empty()).map(|c| c.text.clone()).unwrap_or_default();
        changes.iter_mut().filter(|c| c.text.is_empty()).for_each(|c| c.text.clone_from(&new));
        Ok(())
    }

    /// Reads the program with the changes: each name must be declared where it
    /// was.
    fn means_the_same(&self, read: &Reading, changes: &[Change], new: &str) -> Result<(), String> {
        let touched: HashSet<usize> = changes.iter().map(|c| c.file).collect();
        let anew: Vec<Option<Text>> = (self.own.iter().enumerate())
            .map(|(i, t)| {
                touched.contains(&i).then(|| Text::read(t.name.clone(), changed(&t.src, changes.iter().filter(|c| c.file == i)), t.unit.span.file.0))
            })
            .collect();
        let own: Vec<&Text> = self.own.iter().zip(&anew).map(|(t, n)| n.as_ref().unwrap_or(t)).collect();
        let now = Program { own: &own, of: self.of, needs: self.needs }.read();
        let first = corlib().len();
        let place = |file: usize, at: u32| -> u32 {
            let moved: i64 = changes.iter().filter(|c| c.file == file && c.lo < at).map(|c| c.text.len() as i64 - i64::from(c.hi - c.lo)).sum();
            (i64::from(at) + moved) as u32
        };
        let place_of = |a: At| match (a.file as usize).checked_sub(first) {
            Some(f) => (a.file, place(f, a.lo)),
            None => (a.file, a.lo),
        };
        for (i, names) in read.names.iter().enumerate() {
            let after: HashMap<u32, &Ref> = now.names[i].iter().map(|r| (r.lo, r)).collect();
            for r in names.iter().filter(|r| !r.guess) {
                let same = after.get(&place(i, r.lo)).is_some_and(|n| n.guess || n.at.map(|a| (a.file, a.lo)) == r.at.map(place_of));
                if !same {
                    let line = self.own[i].src[..r.lo as usize].matches('\n').count() + 1;
                    let word = &self.own[i].src[r.lo as usize..r.hi as usize];
                    return Err(format!("there is a `{new}` already: `{word}` at {}:{line} would mean another", short(&self.own[i].name)));
                }
            }
        }
        // (Two of one name, and what the checker says of them.)
        let wrong = |r: &Reading| r.faults.iter().filter(|f| !f.warning).count();
        if wrong(&now) > wrong(read)
            && let Some(f) = now.faults.iter().find(|f| !f.warning && f.message.contains(new)).or(now.faults.iter().find(|f| !f.warning))
        {
            return Err(format!("`{new}` cannot be the name: {}", f.message));
        }
        Ok(())
    }
}

fn short(name: &str) -> &str {
    name.rsplit(['/', '\\']).next().unwrap_or(name)
}

/// `src` with the changes, which are of it and in their order.
pub fn changed<'c>(src: &str, changes: impl Iterator<Item = &'c Change>) -> String {
    let mut out = String::with_capacity(src.len() + 64);
    let mut from = 0;
    for c in changes {
        out.push_str(&src[from..c.lo as usize]);
        out.push_str(&c.text);
        from = c.hi as usize;
    }
    out.push_str(&src[from..]);
    out
}
