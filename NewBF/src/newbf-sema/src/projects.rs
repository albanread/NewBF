//! N42: the projects of a program, and which of them see which.
//!
//! A Beef workspace is several projects, and a project sees the members that
//! its own files and those of the projects it depends on declare, through any
//! number of steps (upstream's `BfModule::GetVisibleProjectSet`). Two projects
//! that do not see each other may each add a field or a method of one name to
//! a type of a third.
//!
//! The corlib is project 0, which everyone sees. A program is project 1, all
//! of it, unless [`set_projects`] says otherwise.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;

use newbf_lexer::FileId;

/// The file ids from here on are the corlib's and the compiler's own; those
/// from the second on say the place of a file, of the corlib's and then the
/// program's, that was written anew.
const OWN_FILES: u32 = 10_000;
const ANEW: std::ops::Range<u32> = 50_000..100_000;

#[derive(Default)]
struct Projects {
    /// The project of each file that is not in project 1.
    of: HashMap<u32, u16>,
    /// Bit `b` of `sees[a]`: `a` depends on `b`.
    sees: Vec<u64>,
    /// The corlib's files, by their number, and the program's, by their ids.
    anew: (u32, Vec<FileId>),
}

thread_local! {
    static PROJECTS: RefCell<Projects> = RefCell::default();
}

/// Say which project each file is in (1 for one that is left out, 0 for what
/// every project sees), and for each project those it names as dependencies:
/// the projects are in the order of their dependencies, each after what it
/// needs. Holds for the programs this thread lowers from here on.
///
/// N49: no project has names for `#if` of its own then; a caller that has them
/// says so after this ([`crate::Workspace::set`] does both).
pub fn set_projects(files: &[(FileId, u16)], needs: &[Vec<u16>]) {
    newbf_parser::names::set_names(None, []);
    set_seen(files, needs);
}

/// The same, of a program that is read already.
pub(crate) fn set_seen(files: &[(FileId, u16)], needs: &[Vec<u16>]) {
    assert!(needs.len() <= 64, "more than 64 projects");
    let mut sees: Vec<u64> = Vec::with_capacity(needs.len());
    for (p, deps) in needs.iter().enumerate() {
        let mut all = 1 | 1 << p;
        for &d in deps {
            all |= sees.get(d as usize).copied().unwrap_or(0) | 1 << d;
        }
        sees.push(all);
    }
    PROJECTS.with(|x| *x.borrow_mut() = Projects { of: files.iter().map(|(f, p)| (f.0, *p)).collect(), sees, anew: (0, Vec::new()) });
}

/// The files that are lowered now, in their order.
pub(crate) fn set_files(corlib: usize, files: impl Iterator<Item = FileId>) {
    PROJECTS.with(|p| p.borrow_mut().anew = (corlib as u32, files.collect()));
}

/// The program's file that `file` is, or was written anew from; `None` for the
/// corlib's.
fn written(file: FileId) -> Option<FileId> {
    if !ANEW.contains(&file.0) {
        return Some(file);
    }
    let old = PROJECTS.with(|p| {
        let anew = &p.borrow().anew;
        (file.0 - ANEW.start).checked_sub(anew.0).and_then(|i| anew.1.get(i as usize).copied())
    });
    old.filter(|f| f.0 < ANEW.start)
}

/// N49: a text that stands in `file`, or that a method there writes, as it is
/// compiled with the names that `#if` knows there; `Err` for what is wrong with
/// its directives.
pub fn live_text(text: &str, file: FileId) -> Result<Cow<'_, str>, String> {
    let live = newbf_parser::live(text, written(file).unwrap_or(FileId(OWN_FILES)));
    match live.errors.first() {
        Some(e) => Err(format!("{}: {}", text[..e.span.lo as usize].matches('\n').count() + 1, e.message)),
        None => Ok(live.text),
    }
}

/// The project of a file.
pub(crate) fn project_of(file: FileId) -> u16 {
    let Some(file) = written(file) else { return 0 };
    if file.0 >= OWN_FILES {
        return 0;
    }
    PROJECTS.with(|p| p.borrow().of.get(&file.0).copied().unwrap_or(1))
}

/// Whether code in the project `from` sees what `to` declares.
pub(crate) fn sees(from: u16, to: u16) -> bool {
    to == 0 || from == to || PROJECTS.with(|p| p.borrow().sees.get(from as usize).is_some_and(|s| s >> to & 1 == 1))
}

/// Whether the program is more than one project.
pub(crate) fn several() -> bool {
    PROJECTS.with(|p| p.borrow().sees.len() > 2)
}

/// The projects that `from` sees, a bit for each.
pub(crate) fn seen_by(from: u16) -> u64 {
    PROJECTS.with(|p| p.borrow().sees.get(from as usize).copied().unwrap_or(1)) | 1 | 1 << from.min(63)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_sees_what_its_dependencies_need() {
        // LibA; LibB and LibC on LibA; Tests on LibB.
        set_projects(&[(FileId(3), 3), (FileId(4), 4)], &[vec![], vec![], vec![1], vec![1], vec![2]]);
        assert_eq!(project_of(FileId(3)), 3);
        assert_eq!((project_of(FileId(0)), project_of(FileId(OWN_FILES))), (1, 0));
        assert!(sees(4, 1) && sees(4, 2) && sees(2, 0) && sees(3, 3));
        assert!(!sees(4, 3) && !sees(2, 3) && !sees(1, 2));
        set_projects(&[], &[]);
        assert!(sees(1, 0) && sees(1, 1));
    }
}
