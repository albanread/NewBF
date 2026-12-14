//! N39: what upstream refuses, and NewBF compiled.
//!
//! Lowering goes straight from the parse tree to typed IR, and the IR has no
//! words for much of what Beef tells apart: an enum is its number there,
//! `char8` is `uint8`, every raw pointer is one type, and nothing says that a
//! name is a `let`, or private. So a program that breaks one of those rules
//! compiled, and ran. This pass reads the program's own files with the types
//! as they are written ([`ty`]), works out the type of each expression
//! ([`infer`]), and reports
//!
//! * a value where its type does not convert to the one wanted ([`conv`]),
//! * an assignment to a `let`, a parameter, a `const` or a `readonly` field,
//!   and the use of a private or protected member from outside ([`access`]),
//! * a method that can end without its `return`, a variable read before it has
//!   a value ([`flow`]), a `switch` that leaves out a case,
//! * a class that leaves out a method its interface or its abstract base asks
//!   for, a type that does not exist ([`decl`]).
//!
//! **The rule it keeps:** it is silent about what it does not know. A type it
//! cannot work out is [`ty::Ty::Unknown`], and nothing is ever said of one, so
//! a gap here leaves an error unreported and never refuses a right program.
//! The corlib's bodies are not read, only its declarations.

mod access;
pub mod ask;
mod conv;
mod cycles;
mod decl;
mod eval;
mod flow;
mod infer;
mod shared;
mod ops;
mod ty;

use newbf_parser::CompUnit;

use crate::build::SourceFile;

/// An error of the program: the file and line it is on, and what is wrong.
pub(crate) struct Refusal {
    pub file: String,
    pub line: u32,
    pub message: String,
    /// Said only where lowering finds a fault on the line too: it knows
    /// members this pass does not.
    pub unsure: bool,
    /// The lines that use a variable made of what is wrong here: what
    /// lowering says of them comes of it.
    pub after: Vec<u32>,
    /// The line as it was read, and where in it (`places.rs`).
    pub near: Option<crate::places::Near>,
}

impl Refusal {
    pub fn text(&self) -> String {
        let text = format!("{}:{}: error: {}", self.file, self.line, newbf_ir::user_name(&self.message));
        crate::places::note(&text, self.near.clone());
        text
    }
}

/// Text put in a file where the program leaves something to be worked out
/// that lowering, without the types as written, would get wrong: the type
/// arguments of a call, the name of an enum.
pub(crate) struct Edit {
    /// Which of the program's files.
    pub file: usize,
    pub at: u32,
    /// Of several at one place: the lower first.
    pub order: i64,
    /// How much of the source it stands for.
    pub over: u32,
    pub text: String,
}

pub(crate) use conv::converts_by_name;
pub(crate) use newbf_parser::NOTE;

/// N41: a field each thread has for itself.
pub(crate) fn is_thread_static(m: &newbf_parser::Member, src: &str) -> bool {
    matches!(m, newbf_parser::Member::Field { attributes, .. } if ty::attr_named(attributes, src, "ThreadStatic"))
}

/// `text` without the types noted in it.
pub(crate) fn without_notes(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find(NOTE) {
        out.push_str(&rest[..i]);
        rest = &rest[i + NOTE.len()..];
        rest = rest.find("*/").map_or(rest, |n| &rest[n + 2..]);
        // Its end: the parenthesis nothing opened.
        let mut depth = 1;
        let end = rest.find(|c: char| {
            depth += i32::from(c == '(') - i32::from(c == ')');
            depth == 0
        });
        match end {
            Some(n) => {
                out.push_str(&without_notes(&rest[..n]));
                rest = &rest[n + 1..];
            }
            None => break,
        }
    }
    out.push_str(rest);
    out
}

/// `src` with the texts in their places.
pub(crate) fn edited(src: &str, edits: &[Edit], file: usize) -> Option<String> {
    let mut mine: Vec<&Edit> = edits.iter().filter(|e| e.file == file).collect();
    if mine.is_empty() {
        return None;
    }
    mine.sort_by_key(|e| (e.at, e.order));
    let mut out = String::with_capacity(src.len() + mine.iter().map(|e| e.text.len()).sum::<usize>());
    let mut from = 0;
    for e in mine {
        // (Inside what another one replaced.)
        if (e.at as usize) < from {
            continue;
        }
        out.push_str(&src[from..e.at as usize]);
        out.push_str(&e.text);
        from = (e.at + e.over) as usize;
    }
    out.push_str(&src[from..]);
    Some(out)
}

thread_local! {
    static WARNINGS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

pub(crate) fn warn(message: String) {
    WARNINGS.with(|w| {
        let mut all = w.borrow_mut();
        if !all.contains(&message) {
            all.push(message);
        }
    });
}

/// N42: what the last program that was lowered on this thread is warned of:
/// `file:line: warning: …`. None of it keeps the program from being built.
pub fn take_warnings() -> Vec<String> {
    WARNINGS.with(|w| std::mem::take(&mut *w.borrow_mut()))
}

/// Give them back, changed.
pub fn set_warnings(all: Vec<String>) {
    WARNINGS.with(|w| *w.borrow_mut() = all);
}

/// Check the program's files against what the language allows. `true`: and
/// nothing more can be read of it (`cycles.rs`).
pub(crate) fn check(prelude: &[(&str, &str)], units: &[CompUnit], files: &[SourceFile<'_>]) -> (Vec<Refusal>, Vec<Edit>, bool) {
    let mut ix = ty::Index::default();
    for ((name, src), unit) in prelude.iter().zip(units) {
        ix.add_file(name, src, unit, false, 0);
    }
    for f in files {
        ix.add_file(f.name, f.src, f.unit, true, crate::projects::project_of(f.file));
    }
    ix.finish();
    let endless = cycles::cycles(&ix);
    if !endless.is_empty() {
        return (endless, Vec::new(), true);
    }
    let mut c = infer::Checker::new(&ix);
    for at in prelude.len()..prelude.len() + files.len() {
        c.file(at, &files[at - prelude.len()].unit.items);
    }
    crate::lower::set_vias(std::mem::take(&mut c.vias));
    WARNINGS.with(|w| *w.borrow_mut() = std::mem::take(&mut c.warnings));
    let (refused, edits) = c.finish();
    (refused, edits, false)
}

/// What the pass alone says of a program, for `newbf-tests`' `check_stats`.
pub struct CheckReport {
    /// `file:line: error: …`
    pub refused: Vec<String>,
    /// How many expressions were read, and those whose type was not found:
    /// the file, the line, the kind, the text, and whether all in it had one.
    pub read: usize,
    pub untyped: Vec<(String, u32, &'static str, String, bool)>,
}

/// Run this pass over the program, and nothing after it. `corlib`: another
/// corlib than ours (upstream's); `its_bodies`: read that one's methods too.
pub fn check_report(files: &[SourceFile<'_>], corlib: &[SourceFile<'_>], its_bodies: bool) -> CheckReport {
    let prelude = if corlib.is_empty() { newbf_corlib::prelude() } else { &[] };
    let units: Vec<CompUnit> = prelude
        .iter()
        .enumerate()
        .map(|(i, (_, src))| newbf_parser::parse_file(src, newbf_lexer::FileId(10_000 + i as u32)).0)
        .collect();
    let mut ix = ty::Index::default();
    for ((name, src), unit) in prelude.iter().zip(&units) {
        ix.add_file(name, src, unit, false, 0);
    }
    for f in corlib {
        ix.add_file(f.name, f.src, f.unit, false, 0);
    }
    for f in files {
        ix.add_file(f.name, f.src, f.unit, true, crate::projects::project_of(f.file));
    }
    ix.finish();
    let mut c = infer::Checker::new(&ix);
    c.untyped = Some(Vec::new());
    let first = prelude.len() + corlib.len();
    if its_bodies {
        c.read_from(prelude.len());
    }
    for (i, f) in corlib.iter().enumerate().filter(|_| its_bodies) {
        c.file(prelude.len() + i, &f.unit.items);
    }
    for (i, f) in files.iter().enumerate() {
        c.file(first + i, &f.unit.items);
    }
    let read = c.read;
    let untyped = c
        .untyped
        .take()
        .unwrap_or_default()
        .into_iter()
        .map(|u| {
            let f = &ix.files[u.file];
            (f.name.to_string(), crate::lower::line_of(f.src, u.at), u.kind, u.at.text(f.src).to_string(), u.first)
        })
        .collect();
    CheckReport { refused: c.finish().0.iter().filter(|r| !r.unsure).map(Refusal::text).collect(), read, untyped }
}
