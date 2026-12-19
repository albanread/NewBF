//! N48: what an editor asks of a program: what each name in it is, and where
//! that is declared; what may stand at a place; what a call takes.
//!
//! The checker finds all of this and forgets it. Where somebody asks, the
//! index has a [`Log`], and the checker writes there what it finds, at the
//! places marked `saw_…`. A compile has none, and asks once for each whether
//! there is one.
//!
//! The texts are read as the editor has them, with the corlib as it is: none
//! of the passes before the check has written in them, so each place is a
//! place of the program. Nothing is lowered, and no method of the program is
//! run.

mod complete;
mod family;
mod outline;
mod saw;
mod text;

use std::borrow::Cow;
use std::cell::RefCell;
use std::sync::OnceLock;

use newbf_lexer::{FileId, Span};
use newbf_parser::CompUnit;

pub use complete::{Calls, Item as Offer, Sig};
pub use family::{Change, changed};
pub use outline::{Symbol, outline};

use super::infer::Checker;
use super::ty::Index;
use saw::named_member;
use crate::build::SourceFile;
use crate::fxmap::HashMap;

/// A file as it was read.
pub struct Text {
    pub name: String,
    pub src: String,
    pub unit: CompUnit,
    /// What could not be read.
    pub unread: Vec<newbf_parser::Diagnostic>,
    /// N49: what its `#warning`s say, and an `#if` without its end.
    pub warned: Vec<newbf_parser::Diagnostic>,
    /// The text without what `#if` leaves out, where that is another.
    live: Option<String>,
    /// The namespace without whose `using` it is not there.
    wanted: &'static str,
}

impl Text {
    /// `id`: another number for each file of a program, below 9000. The names
    /// that `#if` knows in it are those of that number now
    /// (`newbf_parser::names`).
    pub fn read(name: String, src: String, id: u32) -> Text {
        let (unit, unread) = newbf_parser::parse_file(&src, FileId(id));
        let live = newbf_parser::live(&src, FileId(id));
        let warned = live.warnings;
        let live = matches!(live.text, Cow::Owned(_)).then(|| live.text.into_owned());
        Text { name, src, unit, unread, warned, live, wanted: "" }
    }

    /// What the checker reads: it looks at what stands before and after a name.
    fn live(&self) -> &str {
        self.live.as_deref().unwrap_or(&self.src)
    }
}

/// The corlib, read once: the first files of every program here.
pub fn corlib() -> &'static [Text] {
    static ALL: OnceLock<Vec<Text>> = OnceLock::new();
    ALL.get_or_init(|| {
        let own = newbf_corlib::prelude().iter().map(|(name, src)| (*name, *src, ""));
        let more = newbf_corlib::libraries().into_iter().map(|(ns, name, src)| (name, src, ns));
        let read = |(i, (name, src, wanted)): (usize, (&str, &str, &'static str))| Text {
            wanted,
            ..Text::read(name.to_string(), src.to_string(), 10_000 + i as u32)
        };
        own.chain(more).enumerate().map(read).collect()
    })
}

/// A place: a file of the program (the corlib's are the first), and the bytes
/// of a name in it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct At {
    pub file: u32,
    pub lo: u32,
    pub hi: u32,
}

/// What a name is.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum What {
    Namespace,
    Class,
    Struct,
    Enum,
    Interface,
    Delegate,
    Alias,
    TypeParam,
    Field,
    Const,
    Property,
    Method,
    Constructor,
    Mixin,
    Param,
    Local,
    /// A method or a mixin inside a method.
    Inner,
    Case,
    /// `outer:`
    Label,
    Keyword,
    /// A number, a truth or a character: `int`.
    Prim,
}

/// A name in the program, what it is, and where that is declared.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Ref {
    pub lo: u32,
    pub hi: u32,
    pub what: What,
    /// `None`: nowhere (`value` in a setter).
    pub at: Option<At>,
    /// The checker did not find which of several is meant; it is one of them.
    pub guess: bool,
    sure: u8,
}

/// A mistake, or what is warned of.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Fault {
    pub file: u32,
    /// The byte it is at.
    pub lo: u32,
    pub message: String,
    pub warning: bool,
    /// Nobody else warns of it: `delete` twice, a `new` that nothing deletes.
    pub memory: bool,
}

/// What is told of one name.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Told {
    pub lo: u32,
    pub hi: u32,
    /// As one would write it, with its type arguments in place.
    pub text: String,
    /// What it belongs to.
    pub of: String,
    /// Its comment.
    pub comment: String,
    pub at: Option<At>,
    /// `new T(…)`: the constructor that is called, as it is written.
    pub made: String,
}

/// How sure the checker was of what it wrote down: one of several, what was
/// asked by the way, what is so, what is declared there.
const ONE_OF: u8 = 1;
const ASKED: u8 = 3;
const SURE: u8 = 4;
const OWN: u8 = 5;

/// How long one question may take.
const LIMIT: std::time::Duration = std::time::Duration::from_secs(4);

/// What is asked while the checker reads.
#[derive(Default)]
pub(super) struct Log {
    refs: RefCell<HashMap<(u32, u32), Ref>>,
    /// Of a name that is declared here, what it is.
    kinds: RefCell<HashMap<(u32, u32), What>>,
    /// Read only the member around this place.
    within: Option<(u32, u32)>,
    /// The name that is asked about.
    focus: Option<(u32, u32)>,
    told: RefCell<Option<(u8, Told)>>,
    /// The name that is being written.
    caret: Option<(u32, u32)>,
    offers: RefCell<complete::Found>,
    /// Nothing is asked now: what may stand at the caret is being looked up,
    /// and the base of a type that is looked at may be the name at the caret.
    looking: std::cell::Cell<bool>,
    /// The end of what is called, where its arguments are being written.
    call: Option<(u32, u32)>,
    calls: RefCell<Option<(u8, Calls)>>,
    /// When it is to have an answer.
    until: std::cell::Cell<Option<std::time::Instant>>,
    left: RefCell<Vec<Left>>,
    /// Where each namespace is declared first.
    spaces: RefCell<HashMap<String, At>>,
    /// The name that is not there, of which what is wanted is asked.
    aim: Option<(u32, u32)>,
    wanted: RefCell<Option<Wanted>>,
}

/// What a name that is not there would have to be.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Wanted {
    pub name: String,
    pub kind: Want,
    /// The type whose it would be, and the `}` of it that it goes before.
    pub owner: At,
    pub end: u32,
    /// `class`, `struct`, `enum`...: what the owner is.
    pub of: What,
    /// The type of its value, or what a method gives; `None` where it is not
    /// known.
    pub ty: Option<String>,
    /// A method's or a constructor's: the type of each argument, and a name.
    pub args: Vec<(Option<String>, String)>,
    pub is_static: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Want {
    /// A field or a property.
    Value,
    Method,
    Constructor,
    Case,
}

/// The program that is asked about.
pub struct Program<'t> {
    /// Its own files, without the corlib's.
    pub own: &'t [&'t Text],
    /// Whose each of them is (`projects.rs`): 1 where nothing is said.
    pub of: &'t [u16],
    /// What each project depends on, as [`crate::Workspace`] has it.
    pub needs: &'t [Vec<u16>],
}

/// What a type or a `switch` has to have and has not.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Left {
    /// The type's name, or the `switch`.
    pub at: At,
    /// The `}` that it goes before.
    pub end: u32,
    /// `.B`, or `public int F() => default;`
    pub text: String,
    pub case: bool,
}

/// What a whole reading found.
pub struct Reading {
    pub faults: Vec<Fault>,
    pub left: Vec<Left>,
    /// The names in each of the program's own files, in their order.
    pub names: Vec<Vec<Ref>>,
}

impl<'t> Program<'t> {
    /// The file of an [`At`].
    pub fn file(&self, i: u32) -> Option<&'t Text> {
        let lib = corlib();
        lib.get(i as usize).or_else(|| self.own.get((i as usize).checked_sub(lib.len())?).copied())
    }

    /// The number in an [`At`] of the own file `i`.
    pub fn number(&self, i: usize) -> u32 {
        (corlib().len() + i) as u32
    }

    fn index(&self, log: Log) -> Index<'t> {
        let project = |i: usize| self.of.get(i).copied().unwrap_or(1);
        let of: Vec<(FileId, u16)> = self.own.iter().enumerate().map(|(i, t)| (t.unit.span.file, project(i))).collect();
        crate::projects::set_seen(&of, self.needs);
        let mut ix = Index::default();
        ix.log = Some(Box::new(log));
        static EMPTY: CompUnit = CompUnit { span: Span { file: FileId(0), lo: 0, hi: 0 }, items: Vec::new() };
        for t in corlib() {
            let there = t.wanted.is_empty() || self.own.iter().any(|f| f.src.contains(&format!("using {};", t.wanted)) && !f.src.contains(&format!("namespace {}", t.wanted)));
            ix.add_file(&t.name, t.live(), if there { &t.unit } else { &EMPTY }, false, 0);
        }
        for (i, t) in self.own.iter().enumerate() {
            ix.add_file(&t.name, t.live(), &t.unit, true, project(i));
        }
        ix.finish();
        ix
    }

    /// Read all of it: its faults and its names.
    pub fn read(&self) -> Reading {
        crate::take_warnings();
        let ix = self.index(Log::default());
        let first = corlib().len();
        let mut faults = Vec::new();
        for (i, t) in self.own.iter().enumerate() {
            for d in &t.unread {
                // (What is missing is missing after what is there.)
                let mut lo = (d.span.lo as usize).min(t.src.len());
                if d.message.starts_with("expected `") {
                    lo = t.src.get(..lo).map_or(lo, |b| b.trim_end().len());
                }
                faults.push(Fault { file: (first + i) as u32, lo: lo as u32, message: d.message.clone(), warning: false, memory: false });
            }
        }
        let unread = faults.len();
        for (i, t) in self.own.iter().enumerate() {
            faults.extend(t.warned.iter().map(|d| Fault { file: (first + i) as u32, lo: d.span.lo, message: d.message.clone(), warning: true, memory: false }));
        }
        let endless = super::cycles::cycles(&ix);
        if !endless.is_empty() {
            faults.extend(endless.iter().filter_map(|r| self.fault(r)));
            return Reading { faults: self.settled(faults, unread), left: Vec::new(), names: self.names(&ix) };
        }
        if let Some(log) = &ix.log {
            log.until.set(Some(std::time::Instant::now() + 5 * LIMIT));
        }
        let mut c = Checker::new(&ix);
        for (i, t) in self.own.iter().enumerate() {
            c.file(first + i, &t.unit.items);
        }
        c.ix.from.set(0);
        for (i, t) in self.own.iter().enumerate() {
            c.declared_in(first + i, &t.unit.items);
        }
        let mut warned = std::mem::take(&mut c.warnings);
        let (refused, _) = c.finish();
        faults.extend(refused.iter().filter(|r| !r.unsure).filter_map(|r| self.fault(r)));
        let sources: Vec<SourceFile<'_>> =
            self.own.iter().map(|t| SourceFile { file: FileId(0), src: &t.src, unit: &t.unit, name: &t.name }).collect();
        crate::with_columns(&mut warned, &sources);
        faults.extend(warned.iter().filter_map(|w| self.warning(w)));
        // (Its spans say which file by the number the file was read with.)
        let numbered: Vec<SourceFile<'_>> =
            self.own.iter().map(|t| SourceFile { file: t.unit.span.file, src: &t.src, unit: &t.unit, name: &t.name }).collect();
        for d in crate::analyze(&numbered).diagnostics {
            if let Some(i) = self.own.iter().position(|t| t.unit.span.file == d.span.file) {
                faults.push(Fault { file: (first + i) as u32, lo: d.span.lo, message: d.message, warning: true, memory: true });
            }
        }
        let left = ix.log.as_ref().map_or(Vec::new(), |l| l.left.take());
        Reading { faults: self.settled(faults, unread), left, names: self.names(&ix) }
    }

    fn fault(&self, r: &super::Refusal) -> Option<Fault> {
        let i = self.own.iter().position(|t| t.name == r.file)?;
        let src = &self.own[i].src;
        let start = line_start(src, r.line as usize);
        // (The text is the program's own: the place in the line is its place.)
        let lo = match &r.near {
            Some((_, at)) => start + at,
            None => start + src[start..].len() - src[start..].trim_start().len(),
        };
        let message = newbf_ir::user_name(&r.message).into_owned();
        Some(Fault { file: self.number(i), lo: lo.min(src.len()) as u32, message, warning: false, memory: false })
    }

    fn warning(&self, w: &str) -> Option<Fault> {
        let i = self.own.iter().position(|t| w.strip_prefix(t.name.as_str()).is_some_and(|r| r.starts_with(':')))?;
        let mut parts = w[self.own[i].name.len() + 1..].splitn(3, ':');
        let (line, column): (usize, usize) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
        let message = parts.next()?.trim_start().strip_prefix("warning: ")?.to_string();
        let lo = line_start(&self.own[i].src, line) + column - 1;
        Some(Fault { file: self.number(i), lo: lo as u32, message, warning: true, memory: false })
    }

    /// In their order, and of a line that cannot be read that alone; and of a
    /// fault no warning as well.
    fn settled(&self, faults: Vec<Fault>, unread: usize) -> Vec<Fault> {
        let line = |f: &Fault| self.file(f.file).map_or(0, |t| t.src.get(..f.lo as usize).unwrap_or("").matches('\n').count());
        let mut out: Vec<(usize, Fault)> = Vec::new();
        let mut lines: crate::fxmap::HashSet<(u32, usize)> = Default::default();
        let mut wrong: crate::fxmap::HashSet<(u32, usize)> = Default::default();
        for (k, f) in faults.into_iter().enumerate() {
            let l = line(&f);
            if k < unread {
                if lines.insert((f.file, l)) {
                    out.push((l, f));
                }
            } else if !lines.contains(&(f.file, l)) && !(f.warning && wrong.contains(&(f.file, l))) {
                if !f.warning {
                    wrong.insert((f.file, l));
                }
                if !out.iter().any(|(_, o)| *o == f) {
                    out.push((l, f));
                }
            }
        }
        out.sort_by_key(|(_, f)| (f.file, f.lo));
        out.into_iter().map(|(_, f)| f).collect()
    }

    fn names(&self, ix: &Index<'t>) -> Vec<Vec<Ref>> {
        let first = corlib().len();
        let mut out: Vec<Vec<Ref>> = self.own.iter().map(|_| Vec::new()).collect();
        if let Some(log) = &ix.log {
            for ((file, _), r) in log.refs.borrow().iter() {
                if let Some(of) = (*file as usize).checked_sub(first).and_then(|i| out.get_mut(i)) {
                    of.push(*r);
                }
            }
        }
        out.iter_mut().for_each(|v| v.sort_by_key(|r| r.lo));
        out
    }

    /// Read what is around the place alone, with `log` for what is asked.
    fn around<T>(&self, n: u32, at: u32, log: Log, f: impl FnOnce(&mut Checker<'t, '_>) -> Option<T>) -> Option<T> {
        log.until.set(Some(std::time::Instant::now() + LIMIT));
        log.looking.set(true);
        let ix = self.index(Log { within: Some((n, at)), ..log });
        let mut c = Checker::new(&ix);
        // (Where a type is its own base nothing has an end.)
        if !super::cycles::cycles(&ix).is_empty() {
            return None;
        }
        if let Some(log) = &ix.log {
            log.looking.set(false);
        }
        c.file(n as usize, &self.file(n)?.unit.items);
        f(&mut c)
    }

    /// What the name at the byte `at` of the file `n` is, which may be the
    /// corlib's.
    pub fn told(&self, n: u32, at: u32) -> Option<Told> {
        let text = self.file(n)?;
        let word = word_at(&text.src, at)?;
        // `var` is the type of what is after it.
        let rest = &text.src[word.1 as usize..];
        if matches!(&text.src[word.0 as usize..word.1 as usize], "var" | "let") && rest.trim_start_matches([' ', '\t']).starts_with(is_word) && rest.starts_with([' ', '\t']) {
            let next = word.1 + (rest.len() - rest.trim_start_matches([' ', '\t']).len()) as u32;
            return self.told(n, next).map(|t| Told { lo: word.0, hi: word.1, at: None, ..t });
        }
        // (`@x` is a name of its own.)
        let word = if text.src[..word.0 as usize].ends_with('@') { (word.0 - 1, word.1) } else { word };
        let log = Log { focus: Some((n, word.0)), ..Log::default() };
        let found = self.around(n, word.0, log, |c| {
            let told = c.ix.log.as_ref().and_then(|l| l.told.take());
            match told {
                Some((_, t)) => Some(t),
                // (A name that is declared here, or after `using`.)
                None => {
                    c.declared_in(n as usize, &text.unit.items);
                    c.ix.log.as_ref().and_then(|l| l.told.take()).map(|t| t.1)
                }
            }
        })?;
        Some(Told { lo: word.0, hi: word.1, ..found })
    }
}

impl<'t> Program<'t> {
    /// What the name at the byte `at` of the file `n`, which is not there,
    /// is wanted as.
    pub fn wanted(&self, n: u32, at: u32) -> Option<Wanted> {
        let text = self.file(n)?;
        let word = word_at(&text.src, at)?;
        let log = Log { aim: Some((n, word.0)), ..Log::default() };
        self.around(n, word.0, log, |c| c.ix.log.as_ref().and_then(|l| l.wanted.take()))
    }
}

/// What the name at the byte `at` of the corlib's file `i` is.
pub fn told_in_corlib(i: usize, at: u32) -> Option<Told> {
    let t = corlib().get(i)?;
    let wants = if t.wanted.is_empty() { String::new() } else { format!("using {};", t.wanted) };
    let own = Text::read(String::new(), wants, 1);
    Program { own: &[&own], of: &[], needs: &[] }.told(i as u32, at)
}

/// The byte where the line `n`, from 1, begins.
fn line_start(src: &str, n: usize) -> usize {
    match n {
        0 | 1 => 0,
        n => src.match_indices('\n').nth(n - 2).map_or(src.len(), |(i, _)| i + 1),
    }
}

pub fn is_type(w: What) -> bool {
    matches!(w, What::Class | What::Struct | What::Enum | What::Interface | What::Delegate | What::Alias)
}

pub fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The name that the byte `at` is in, or at the end of.
pub fn word_at(src: &str, at: u32) -> Option<(u32, u32)> {
    let at = (at as usize).min(src.len());
    let (a, b) = (src.get(..at)?, src.get(at..)?);
    let lo = a.trim_end_matches(is_word).len();
    let hi = at + b.len() - b.trim_start_matches(is_word).len();
    (hi > lo && !src[lo..].starts_with(|c: char| c.is_ascii_digit())).then_some((lo as u32, hi as u32))
}
