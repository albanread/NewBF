//! N39: what must not compile. Each `.bf` in `beef-tests/refuse-corpus/` is a
//! program whose offending lines end with `// refuse: <text>`: an error that
//! holds the text must be reported on each, and no error on any other line.
//! `// warn: <text>` (N42) is the same for a warning.

use std::collections::BTreeMap;
use std::path::PathBuf;

use newbf_lexer::FileId;
use newbf_parser::parse_file;
use newbf_sema::SourceFile;

fn corpus_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../beef-tests/refuse-corpus")
}

/// The errors of a program, by line.
fn errors(src: &str, name: &str) -> BTreeMap<u32, Vec<String>> {
    let (unit, pdiags) = parse_file(src, FileId(0));
    let mut out: BTreeMap<u32, Vec<String>> = BTreeMap::new();
    if !pdiags.is_empty() {
        for d in &pdiags {
            let line = src[..d.span.lo as usize].matches('\n').count() as u32 + 1;
            out.entry(line).or_default().push(d.message.clone());
        }
        return out;
    }
    let files = [SourceFile { file: FileId(0), src, unit: &unit, name }];
    let (_, emit) = newbf_comptime::run_emission(&files).expect("comptime emission succeeds");
    for d in &emit.diagnostics {
        let (line, message) = d
            .strip_prefix(&format!("{name}:"))
            .and_then(|r| r.split_once(':'))
            .unwrap_or_else(|| panic!("{name}: an error without its line: {d}"));
        // (N47: and its column, which the line has.)
        let col = message.split_once(':').and_then(|m| m.0.parse::<usize>().ok()).unwrap_or_else(|| panic!("an error without its column: {d}"));
        let text = line.parse::<usize>().ok().and_then(|n| src.split('\n').nth(n - 1)).unwrap_or("");
        assert!(col >= 1 && col <= text.len() + 1, "{d}");
        out.entry(line.parse().expect("a line number")).or_default().push(message.to_string());
    }
    out
}

#[test]
fn refused_lines_are_refused_and_no_others() {
    let mut files: Vec<PathBuf> = std::fs::read_dir(corpus_dir())
        .expect("refuse-corpus exists")
        .map(|e| e.expect("a directory entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "bf"))
        .collect();
    files.sort();
    assert!(!files.is_empty());
    let mut wrong = Vec::new();
    for path in files {
        let src = std::fs::read_to_string(&path).expect("readable");
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let mut got = errors(&src, &name);
        let mut warned = newbf_sema::take_warnings();
        for (i, line) in src.lines().enumerate() {
            let Some((_, want)) = line.split_once("// warn: ") else { continue };
            let at = format!("{name}:{}:", i + 1);
            match warned.iter().position(|w| w.starts_with(&at) && w.contains(": warning: ") && w.contains(want.trim())) {
                Some(k) => drop(warned.remove(k)),
                None => wrong.push(format!("{at}not warned of: {}", line.trim())),
            }
        }
        wrong.extend(warned);
        for (i, line) in src.lines().enumerate() {
            let n = i as u32 + 1;
            let found = got.remove(&n).unwrap_or_default();
            match line.split_once("// refuse: ") {
                Some((_, want)) => {
                    if !found.iter().any(|d| d.contains(want.trim())) {
                        wrong.push(format!("{name}:{n}: not refused: {} (got {found:?})", line.trim()));
                    }
                }
                None => wrong.extend(found.iter().map(|d| format!("{name}:{n}: refused: {d}"))),
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
