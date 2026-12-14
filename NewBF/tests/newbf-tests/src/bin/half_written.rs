//! N47: programs as they are while somebody types. Every `.bf` of a folder is
//! cut off at points all over it, and has single tokens taken out; the check of
//! each must end, must not panic, and must say where each mistake is.
//!
//! ```sh
//! cargo run --release -p newbf-tests --bin half_written -- DIR [--each N] [--shard I/OF] [--from K] [--show K]
//! ```
//!
//! `--each N`: so many cuts and so many tokens of each program (6). `--show K`
//! writes case `K` out. The cases are the same in every run.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use newbf_tests::half_written::{Case, cases, check};

/// Longer than this for one case is a hang.
const LIMIT: Duration = Duration::from_secs(20);

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = args.next().expect("a folder of .bf files");
    let (mut each, mut shard, mut of, mut from, mut show, mut child) = (6, 0, 1, 0, None, false);
    while let Some(a) = args.next() {
        let mut n = || args.next().expect("a value");
        match a.as_str() {
            "--each" => each = n().parse().unwrap(),
            "--from" => from = n().parse().unwrap(),
            "--show" => show = Some(n().parse::<usize>().unwrap()),
            "--shard" => {
                let v = n();
                let (i, k) = v.split_once('/').expect("I/OF");
                (shard, of) = (i.parse().unwrap(), k.parse().unwrap());
            }
            "--child" => child = true,
            a => panic!("what is {a}?"),
        }
    }
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir).expect("a folder").flatten().map(|e| e.path()).collect();
    files.retain(|p| p.extension().is_some_and(|x| x == "bf"));
    files.sort();
    let all: Vec<(PathBuf, Case)> = files
        .iter()
        .flat_map(|p| {
            let src = std::fs::read_to_string(p).unwrap_or_default();
            cases(&src, each).into_iter().map(|c| (p.clone(), c)).collect::<Vec<_>>()
        })
        .collect();
    if let Some(k) = show {
        print!("{}", all[k].1.text);
        return;
    }
    if child {
        return run_cases(&all, from, shard, of);
    }
    let (mut from, mut bad) = (from, 0);
    loop {
        let (last, ended) = watch(&dir, each, from, shard, of, &mut bad, &all);
        if ended {
            break;
        }
        bad += 1;
        println!("DIED {last} {} {}", name(&all[last].0), all[last].1.what);
        from = last + 1;
    }
    println!("{} cases, {bad} bad", all.len().div_ceil(of));
}

fn name(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn watch(dir: &str, each: usize, from: usize, shard: usize, of: usize, bad: &mut usize, all: &[(PathBuf, Case)]) -> (usize, bool) {
    let mut c = Command::new(std::env::current_exe().unwrap())
        .args([dir, "--child", "--each", &each.to_string(), "--from", &from.to_string(), "--shard", &format!("{shard}/{of}")])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("the same program again");
    let mut last = from;
    for line in BufReader::new(c.stdout.take().unwrap()).lines().map_while(Result::ok) {
        if let Some(k) = line.strip_prefix("\u{1}at ") {
            last = k.parse().unwrap_or(last);
        } else if let Some(m) = line.strip_prefix("\u{1}bad ") {
            *bad += 1;
            println!("BAD {last} {} {}: {m}", name(&all[last].0), all[last].1.what);
        }
    }
    (last, c.wait().is_ok_and(|s| s.success()))
}

static NOW: AtomicU64 = AtomicU64::new(0);

fn run_cases(all: &[(PathBuf, Case)], from: usize, shard: usize, of: usize) {
    let start = Instant::now();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_millis(200));
            if start.elapsed() > Duration::from_millis(NOW.load(Ordering::Relaxed)) + LIMIT {
                std::process::exit(9);
            }
        }
    });
    let say = |s: String| {
        let mut o = std::io::stdout().lock();
        let _ = writeln!(o, "\u{1}{s}");
        let _ = o.flush();
    };
    std::thread::scope(|s| {
        let work = || {
            for (k, (path, case)) in all.iter().enumerate().skip(from).filter(|(k, _)| k % of == shard) {
                NOW.store(start.elapsed().as_millis() as u64, Ordering::Relaxed);
                say(format!("at {k}"));
                let t = Instant::now();
                match std::panic::catch_unwind(|| check(&case.text, &name(path))) {
                    Err(e) => {
                        let m = e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()));
                        say(format!("bad panic: {}", m.unwrap_or_default().replace('\n', " ")));
                    }
                    Ok(wrong) => wrong.iter().for_each(|w| say(format!("bad {}", w.replace('\n', " ")))),
                }
                if t.elapsed() > Duration::from_secs(3) {
                    say(format!("bad slow: {:.1} s", t.elapsed().as_secs_f64()));
                }
            }
        };
        std::thread::Builder::new().stack_size(8 << 20).spawn_scoped(s, work).unwrap();
    });
}
