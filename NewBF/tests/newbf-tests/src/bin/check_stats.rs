//! N40: what the checking pass alone says of Beef files, and how many of
//! their expressions it finds no type for.
//!
//! ```sh
//! cargo run -p newbf-tests --bin check_stats -- [--each] [--all] [-v] FILE|DIR…
//! ```
//!
//! All the files are one program; with `--each`, every file is one of its own
//! (`--with DIR` adds that directory to each). `--all` counts an expression
//! that has one without a type in it too; `-v` lists them. `--corlib DIR` takes
//! that corlib (upstream's) for ours, and `--bodies` reads its methods too.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use newbf_lexer::FileId;
use newbf_parser::parse_file;
use newbf_sema::{CheckReport, SourceFile, check_report};

fn beef_files(p: &Path, out: &mut Vec<PathBuf>) {
    if p.is_dir() {
        let mut all: Vec<PathBuf> = std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).collect();
        all.sort();
        all.iter().for_each(|p| beef_files(p, out));
    } else if p.extension().is_some_and(|x| x == "bf") {
        out.push(p.to_path_buf());
    }
}

fn sources(paths: &[PathBuf]) -> Vec<(String, String)> {
    let text = |p: &PathBuf| {
        let src = std::fs::read(p).ok()?;
        Some((p.file_name()?.to_string_lossy().into_owned(), String::from_utf8_lossy(&src).replace('\u{feff}', "")))
    };
    paths.iter().filter_map(text).collect()
}

fn report(paths: &[PathBuf], corlib: &[PathBuf], bodies: bool) -> CheckReport {
    let (lib, own) = (sources(corlib), sources(paths));
    let all: Vec<&(String, String)> = lib.iter().chain(&own).collect();
    let mut unread = Vec::new();
    let parse = |(i, (name, s)): (usize, &&(String, String))| {
        let (unit, diags) = parse_file(s, FileId(i as u32));
        if i >= lib.len() || bodies {
            unread.extend(diags.iter().map(|d| {
                let line = s[..(d.span.lo as usize).min(s.len())].matches('\n').count() + 1;
                format!("{name}:{line}: parse error: {}", d.message)
            }));
        }
        unit
    };
    let units: Vec<_> = all.iter().enumerate().map(parse).collect();
    let files: Vec<SourceFile<'_>> = all
        .iter()
        .zip(&units)
        .enumerate()
        .map(|(i, ((name, src), unit))| SourceFile { file: FileId(i as u32), src, unit, name })
        .collect();
    let (lib, own) = files.split_at(lib.len());
    let mut r = check_report(own, lib, bodies);
    r.refused.splice(0..0, unread);
    r
}

fn main() {
    let (mut each, mut all, mut verbose, mut bodies) = (false, false, false, false);
    let (mut files, mut with, mut corlib) = (Vec::new(), Vec::new(), Vec::new());
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--each" => each = true,
            "--all" => all = true,
            "-v" => verbose = true,
            "--bodies" => bodies = true,
            "--corlib" => beef_files(Path::new(&args.next().expect("--corlib DIR")), &mut corlib),
            "--with" => beef_files(Path::new(&args.next().expect("--with DIR")), &mut with),
            p => beef_files(Path::new(p), &mut files),
        }
    }
    let programs: Vec<Vec<PathBuf>> = if each {
        files.iter().map(|f| std::iter::once(f.clone()).chain(with.iter().filter(|w| *w != f).cloned()).collect()).collect()
    } else {
        vec![files.iter().chain(&with).cloned().collect()]
    };
    let (mut read, mut untyped, mut refused) = (0, 0, 0);
    let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
    for p in &programs {
        let own = p.first().and_then(|p| p.file_name()).unwrap_or_default().to_string_lossy().into_owned();
        let r = report(p, &corlib, bodies);
        read += r.read;
        for e in r.refused.iter().filter(|e| !each || e.starts_with(&own)) {
            println!("{e}");
            refused += 1;
        }
        for (file, line, kind, text, _) in r.untyped.iter().filter(|u| all || u.4) {
            untyped += 1;
            *kinds.entry(kind).or_default() += 1;
            if verbose {
                println!("{file}:{line}: [{kind}] {}", text.split_whitespace().collect::<Vec<_>>().join(" "));
            }
        }
    }
    let mut kinds: Vec<_> = kinds.into_iter().collect();
    kinds.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    println!("{} programs, {refused} refusals, {read} expressions read, {untyped} without a type", programs.len());
    for (k, n) in kinds {
        println!("{n:6} {k}");
    }
}
