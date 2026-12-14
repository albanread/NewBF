//! N48: what an editor asks, of every `.bf` file of a folder, each a program of
//! its own.
//!
//! ```sh
//! cargo run --release -p newbf-tests --bin editor_check -- names DIR [-v]
//! cargo run --release -p newbf-tests --bin editor_check -- rename DIR [N] [FROM]
//! cargo run --release -p newbf-tests --bin editor_check -- typed DIR [EACH] [I/OF]
//! cargo run --release -p newbf-tests --bin editor_check -- faults DIR
//! ```
//!
//! `names` looks for the declaration of every name, and says which have none.
//! `rename` changes N names, one at a time, to one that nothing has, and runs
//! each program: it must give what it says it gives. `typed` cuts each program
//! off and takes tokens out, and asks there: nothing may panic, nor take five
//! seconds. `faults` says where the checker alone finds a mistake that the
//! whole check does not.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use newbf_tests::half_written::cases;
use newbf_tests::names::{faults, names};
use newbf_tests::rename::{may_be_refused, renamed, word};
use newbf_tests::run::{expected, run_named};
use newbf_tests::typed;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::thread::Builder::new().stack_size(256 << 20).spawn(move || work(&args)).unwrap().join().unwrap();
}

fn work(args: &[String]) {
    let [what, dir, rest @ ..] = args else { panic!("what, and a folder") };
    let mut files: Vec<PathBuf> = if Path::new(dir).is_file() { vec![dir.into()] } else { std::fs::read_dir(dir).expect("a folder").flatten().map(|e| e.path()).collect() };
    files.retain(|p| p.extension().is_some_and(|x| x == "bf"));
    files.sort();
    let number = |i: usize, or: usize| rest.get(i).and_then(|n| n.parse().ok()).unwrap_or(or);
    match what.as_str() {
        "names" => all_names(&files, rest.iter().any(|a| a == "-v")),
        "rename" => all_renames(&files, number(0, 300), number(1, 0)),
        "typed" => all_typed(&files, number(0, 2), rest.get(1).and_then(|v| v.split_once('/')).map_or((0, 1), |(i, k)| (i.parse().unwrap(), k.parse().unwrap()))),
        "faults" => all_faults(&files),
        // (The text with the name at that byte changed.)
        "renamed" => print!("{}", renamed(&read(&files[0]), number(0, 0) as u32, "nbOther").unwrap_or_else(|e| format!("// {e}\n"))),
        // (One program, in a process that may end with it.)
        "run" => {
            let src = read(&files[0]);
            let got = run_named(&src, &name(&files[0]));
            println!("\u{1}gave {got}");
        }
        w => panic!("what is {w}?"),
    }
}

fn read(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap_or_default()
}

fn name(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn all_faults(files: &[PathBuf]) {
    let (mut all, mut wrong) = (0, 0);
    for f in files {
        let (n, bad) = faults(&read(f), &name(f));
        all += n;
        wrong += bad.len();
        bad.iter().for_each(|b| println!("{b}"));
    }
    println!("{} files, {all} mistakes: {wrong} that the whole check does not tell", files.len());
}

fn all_typed(files: &[PathBuf], each: usize, (shard, of): (usize, usize)) {
    let (mut n, mut bad, mut slowest) = (0, 0, Duration::ZERO);
    let one: Option<usize> = std::env::var("ONE").ok().and_then(|n| n.parse().ok());
    let all = files.iter().flat_map(|p| cases(&read(p), each).into_iter().map(move |c| (p, c)));
    for (k, (p, case)) in all.enumerate() {
        if k % of != shard || one.is_some_and(|o| o != k) {
            continue;
        }
        n += 1;
        let whole = read(p);
        // (For one that ends the process.)
        eprintln!("{k} {} {}", name(p), case.what);
        let t = Instant::now();
        let done = std::panic::catch_unwind(|| typed::ask(&whole, &case));
        let took = t.elapsed();
        slowest = slowest.max(took);
        if done.is_err() || took > Duration::from_secs(5) {
            bad += 1;
            println!("BAD {} {}: {:.1} s", name(p), case.what, took.as_secs_f64());
        }
    }
    println!("{n} cases, {bad} bad; the slowest took {:.2} s", slowest.as_secs_f64());
}

fn all_renames(files: &[PathBuf], n: usize, from: usize) {
    let dir = std::env::temp_dir().join(format!("newbf-rename-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut all: Vec<(&PathBuf, u32)> = Vec::new();
    for f in files {
        all.extend(newbf_tests::rename::names(&read(f)).into_iter().map(|lo| (f, lo)));
    }
    let (mut done, mut bad) = (0, 0);
    let mut not: BTreeMap<String, usize> = BTreeMap::new();
    let mut k = from;
    while done < n {
        // (The same names in every run, from all over.)
        let (f, lo) = all[(k * 7919 + 13) % all.len()];
        k += 1;
        let src = read(f);
        let line = src[..lo as usize].matches('\n').count() + 1;
        let w = word(&src, lo);
        match renamed(&src, lo, "nbOther") {
            Err(why) => {
                let known = may_be_refused(&why);
                *not.entry(why.clone()).or_default() += 1;
                if !known {
                    println!("REFUSED {} {}:{line} `{w}`: {why}", k - 1, name(f));
                }
            }
            Ok(new) => {
                done += 1;
                let path = dir.join(name(f));
                std::fs::write(&path, &new).unwrap();
                let run = |p: &Path| {
                    let o = Command::new(std::env::current_exe().unwrap()).arg("run").arg(p).output().unwrap();
                    let out = String::from_utf8_lossy(&o.stdout).into_owned();
                    let (said, gave) = out.rsplit_once("\u{1}gave ").map_or((out.clone(), None), |(s, g)| (s.to_string(), g.trim().parse::<i32>().ok()));
                    (said, gave)
                };
                let got = run(&path);
                if got.1 != expected(&src) {
                    bad += 1;
                    println!("BAD {} {}:{line} `{w}`: gives {:?}", k - 1, name(f), got.1);
                    if got.1.is_none() {
                        let _ = std::fs::copy(&path, dir.join(format!("bad-{}", k - 1)));
                    }
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    println!("{done} names changed, {bad} bad; refused: {}", not.values().sum::<usize>());
    for (why, n) in not.iter().filter(|(w, _)| may_be_refused(w)) {
        println!("{n:6} {why}");
    }
}

fn all_names(files: &[PathBuf], each: bool) {
    let (mut all, mut wrong, mut none, mut built_in, mut guessed) = (0, 0, 0, 0, 0);
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    for f in files {
        let name = f.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let n = names(&std::fs::read_to_string(f).unwrap_or_default(), &name);
        all += n.all;
        wrong += n.wrong.len();
        none += n.none.len();
        built_in += n.built_in;
        guessed += n.guessed;
        for (l, c, w, is) in &n.wrong {
            println!("WRONG {name}:{l}:{c}: `{w}` is {is}");
        }
        for (l, c, w, before) in &n.none {
            *kinds.entry(if before == "." || before == "[" { format!("{before}{w}") } else { w.clone() }).or_default() += 1;
            if each {
                println!("NONE {name}:{l}:{c}: {before} {w}");
            }
        }
    }
    let mut kinds: Vec<_> = kinds.into_iter().collect();
    kinds.sort_by_key(|k| std::cmp::Reverse(k.1));
    for (k, n) in kinds.iter().take(60) {
        println!("{n:6} {k}");
    }
    println!("{} files, {all} names: {wrong} of another name, {none} without a declaration, {built_in} the compiler's own, {guessed} one of several", files.len());
}
