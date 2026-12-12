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
mod conv;
mod decl;
mod flow;
mod infer;
mod ops;
mod ty;

use newbf_parser::CompUnit;

use crate::build::SourceFile;

/// An error of the program: the file and line it is on, and what is wrong.
pub(crate) struct Refusal {
    pub file: String,
    pub line: u32,
    pub message: String,
}

impl Refusal {
    pub fn text(&self) -> String {
        format!("{}:{}: error: {}", self.file, self.line, self.message)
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
        out.push_str(&src[from..e.at as usize]);
        out.push_str(&e.text);
        from = (e.at + e.over) as usize;
    }
    out.push_str(&src[from..]);
    Some(out)
}

/// Check the program's files against what the language allows.
pub(crate) fn check(prelude: &[(&str, &str)], units: &[CompUnit], files: &[SourceFile<'_>]) -> (Vec<Refusal>, Vec<Edit>) {
    let mut ix = ty::Index::default();
    for ((name, src), unit) in prelude.iter().zip(units) {
        ix.add_file(name, src, unit, false);
    }
    for f in files {
        ix.add_file(f.name, f.src, f.unit, true);
    }
    ix.finish();
    let mut c = infer::Checker::new(&ix);
    for at in prelude.len()..prelude.len() + files.len() {
        c.file(at, &files[at - prelude.len()].unit.items);
    }
    c.finish()
}
