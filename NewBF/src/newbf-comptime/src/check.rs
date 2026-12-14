//! N47: the mistakes of a program, for an editor that asks while somebody
//! types: nothing is made of it, and it may be half-written.

use std::collections::HashSet;

use newbf_lexer::FileId;
use newbf_parser::parse_file;
use newbf_sema::SourceFile;

use crate::emit::{EmitConfig, place, run_emission_inner, run_generators};

/// What is wrong, and where: the file by the name it was given, the line and
/// the column (in bytes) from 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mistake {
    pub file: String,
    pub line: usize,
    pub column: usize,
    pub message: String,
    pub warning: bool,
}

impl std::fmt::Display for Mistake {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let what = if self.warning { "warning" } else { "error" };
        write!(f, "{}:{}:{}: {what}: {}", self.file, self.line, self.column, self.message)
    }
}

/// The mistakes of the program that `files` (names and texts) are, in their
/// order.
///
/// A file that cannot be read whole is checked as far as it can be: on a line
/// where something is missing only that is told. No `[Comptime]` method of
/// such a program is run, and if one would have written a part of it, only
/// what cannot be read is told.
pub fn check(files: &[(String, String)]) -> Vec<Mistake> {
    look(files, true).0
}

/// The same; and whether that is all that is known of the program. It is not
/// where a `[Comptime]` method would have written a part of it and is not run:
/// those of a program that cannot be read whole, and none but with `run`.
pub fn check_as(files: &[(String, String)], run: bool) -> (Vec<Mistake>, bool) {
    look(files, run)
}

fn look(files: &[(String, String)], run: bool) -> (Vec<Mistake>, bool) {
    let mut out: Vec<Mistake> = Vec::new();
    let mut units = Vec::new();
    for (i, (name, src)) in files.iter().enumerate() {
        let (unit, unread) = parse_file(src, FileId(i as u32));
        units.push(unit);
        for d in unread {
            // What is missing is missing after what is there, not before the
            // next word, which may be lines below.
            let mut lo = (d.span.lo as usize).min(src.len());
            if d.message.starts_with("expected `") {
                lo = src.get(..lo).map_or(lo, |b| b.trim_end().len());
            }
            let (line, column) = place_of(src, lo);
            // (The first on a line: the others come of it.)
            if !out.iter().any(|m| m.file == *name && m.line == line) {
                out.push(Mistake { file: name.clone(), line, column, message: d.message, warning: false });
            }
        }
    }
    let whole = out.is_empty() && run;
    let files: Vec<SourceFile<'_>> = files
        .iter()
        .zip(&units)
        .enumerate()
        .map(|(i, ((name, src), unit))| SourceFile { file: FileId(i as u32), src, unit, name })
        .collect();
    newbf_sema::take_warnings();
    let mut made = false;
    let all = run_emission_inner(&files, &EmitConfig::default(), |m| {
        made = !whole;
        if whole { run_generators(m) } else { Err(String::new()) }
    });
    let mut said = match all {
        _ if made => Vec::new(),
        Ok((mut module, mut outcome)) => {
            outcome.diagnostics.append(&mut module.diagnostics);
            place(&mut outcome, &files);
            outcome.diagnostics
        }
        Err(e) => vec![e],
    };
    let warned = newbf_sema::take_warnings();
    said.extend(if made { Vec::new() } else { warned });
    let unread: HashSet<(String, usize)> = out.iter().map(|m| (m.file.clone(), m.line)).collect();
    for d in said {
        let m = read(&d, &files);
        if !unread.contains(&(m.file.clone(), m.line)) && !out.contains(&m) {
            out.push(m);
        }
    }
    let at = |m: &Mistake| files.iter().position(|f| f.name == m.file).unwrap_or(files.len());
    out.sort_by_key(|m| (at(m), m.line, m.column));
    (out, !made)
}

/// What is wrong with the program of `files` where the check of it ended the
/// process: `said` is what that one wrote to its standard error.
pub fn ended(files: &[(String, String)], said: &str) -> Mistake {
    let units: Vec<_> = files.iter().map(|_| parse_file("", FileId(0)).0).collect();
    let files: Vec<SourceFile<'_>> =
        files.iter().zip(&units).map(|((name, src), unit)| SourceFile { file: FileId(0), src, unit, name }).collect();
    let comptime = said.lines().find(|l| l.contains(": error: the [Comptime] method `"));
    let mut text = [comptime.map_or_else(
        || {
            let why = said.lines().find(|l| l.contains("panicked at") || l.contains("overflowed") || l.contains("exception"));
            format!("NewBF itself failed here, and can tell no more of this program: {}", why.unwrap_or("it was stopped").trim())
        },
        str::to_string,
    )];
    newbf_sema::with_columns(&mut text, &files);
    read(&text[0], &files)
}

/// The line and the column of the byte `lo` of `src`.
fn place_of(src: &str, lo: usize) -> (usize, usize) {
    let before = src.get(..lo.min(src.len())).unwrap_or(src);
    let from = before.rfind('\n').map_or(0, |i| i + 1);
    (before.matches('\n').count() + 1, before.len() - from + 1)
}

/// `file:line:column: error: …`. One without a place is of a text that the
/// program made itself, or of the corlib's that did: it is told where the
/// program first has something of the kind, else at its first line.
fn read(d: &str, files: &[SourceFile<'_>]) -> Mistake {
    let of = files.iter().filter(|f| d.strip_prefix(f.name).is_some_and(|r| r.starts_with(':'))).max_by_key(|f| f.name.len());
    let placed = of.and_then(|f| {
        let mut parts = d[f.name.len() + 1..].splitn(3, ':');
        let (line, column) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
        let rest = parts.next()?.trim_start();
        let (warning, message) = match rest.strip_prefix("warning: ") {
            Some(m) => (true, m),
            None => (false, rest.strip_prefix("error: ").unwrap_or(rest)),
        };
        Some(Mistake { file: f.name.to_string(), line, column, message: message.to_string(), warning })
    });
    placed.unwrap_or_else(|| {
        let makes = ["Compiler.Emit", "Compiler.Mixin", "Comptime", "EmitGenerator"];
        let at = makes.iter().find_map(|w| files.iter().find_map(|f| Some((f, f.src.find(w)?)))).or(files.first().map(|f| (f, 0)));
        let (line, column) = at.map_or((1, 1), |(f, lo)| place_of(f.src, lo));
        let file = at.map_or(String::new(), |(f, _)| f.name.to_string());
        Mistake { file, line, column, message: d.to_string(), warning: false }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(src: &str) -> Vec<String> {
        check(&[("a.bf".into(), src.into())]).iter().map(Mistake::to_string).collect()
    }

    #[test]
    fn each_mistake_has_its_column() {
        let all = said("using System;\nclass Program {\n\tpublic static int32 Main() {\n\t\tint x = \"s\";\n\t\treturn Foo(1);\n\t}\n}\n");
        assert_eq!(all.len(), 2, "{all:?}");
        assert!(all[0].starts_with("a.bf:4:11: error: cannot convert"), "{all:?}");
        assert!(all[1].starts_with("a.bf:5:10: error: the name `Foo`"), "{all:?}");
    }

    #[test]
    fn what_is_missing_is_told_where_it_is() {
        let all = said("class Program {\n\tpublic static int32 Main() {\n\t\tint a = 1\n\n\t\treturn 0;\n\t}\n}\n");
        assert_eq!(all.len(), 1, "{all:?}");
        assert!(all[0].starts_with("a.bf:3:12: error: expected `;`"), "{all:?}");
    }

    #[test]
    fn half_a_program_is_checked_too() {
        let all = said("class Program {\n\tstatic int F() { return true; }\n\tpublic static int32 Main() {\n\t\treturn 1 +;\n\t}\n}\n");
        assert_eq!(all.len(), 2, "{all:?}");
        assert!(all[0].starts_with("a.bf:2:26: error: cannot convert"), "{all:?}");
        assert!(all[1].starts_with("a.bf:4:13: error: expected an expression"), "{all:?}");
        assert!(said("class Program { static void M(int a) { M(..").iter().all(|m| m.starts_with("a.bf:1:")));
    }
}
