//! N48: a name of a program is changed to one that nothing has, as an editor
//! does it: the program must be what it was.

use newbf_sema::ask::{Program, Text, changed};

use crate::names::read;

/// The names of `src` that have a declaration in it: the byte of each.
pub fn names(src: &str) -> Vec<u32> {
    let (_, found) = read(src, "a.bf");
    let first = newbf_sema::ask::corlib().len() as u32;
    found.names[0].iter().filter(|r| r.at.is_some_and(|a| a.file >= first)).map(|r| r.lo).collect()
}

/// `src` with the name at `lo` changed to `new` wherever it means the same, or
/// why that cannot be.
pub fn renamed(src: &str, lo: u32, new: &str) -> Result<String, String> {
    let t = Text::read("a.bf".into(), src.into(), 0);
    let p = Program { own: &[&t], of: &[], needs: &[] };
    let found = p.read();
    let all = p.rename(&found, 0, lo, new)?;
    if all.is_empty() {
        return Err("nothing is changed".into());
    }
    Ok(changed(src, all.iter()))
}

/// The word at `lo`.
pub fn word(src: &str, lo: u32) -> &str {
    let rest = &src[lo as usize..];
    &rest[..rest.find(|c| !newbf_sema::ask::is_word(c) && c != '@').unwrap_or(rest.len())]
}

/// Whether a refusal says something true of the program, and is no fault of
/// the change: names that are words, the corlib's.
pub fn may_be_refused(why: &str) -> bool {
    ["corlib", "a word of the language", "a namespace is in many files", "the program begins at", "is what the language calls", "outside of the program", "no name here"].iter().any(|w| why.contains(w))
}
