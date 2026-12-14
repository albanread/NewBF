//! The check that a compile makes, in a process of its own: it makes the
//! program, and may run its `[Comptime]` methods, which may never end.
//!
//! That process is this program again, as it was started, with [`ASKED`] in
//! its environment. It reads the program from its input and writes what is
//! wrong with it.

use std::io::{Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use newbf_comptime::Mistake;
use newbf_parser::names::{Names, set_names};

use crate::json::{Json, map};

/// `run`, or `look` where no `[Comptime]` method is to run.
const ASKED: &str = "NEWBF_LSP_CHECK";

/// What comes before the answer: above it is what the program's own methods
/// wrote.
const CHECKED: &str = "\u{1}checked\n";

/// How long a `[Comptime]` method may run, and how long all of it may take.
const COMPTIME: Duration = Duration::from_secs(10);
const ALL: Duration = Duration::from_secs(30);

/// What was found. `known` is false where a part of the program was not made.
pub struct Found {
    pub mistakes: Vec<Mistake>,
    pub known: bool,
}

/// A check that runs.
pub struct Running(Arc<Mutex<Option<Child>>>);

impl Running {
    pub fn stop(&self) {
        if let Ok(mut c) = self.0.lock()
            && let Some(mut c) = c.take()
        {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Check `program` (as `Snap::told` has it), and give what was found to
/// `done`; nothing, where it was stopped.
pub fn start(program: Json, run: bool, done: impl FnOnce(Option<Found>) + Send + 'static) -> Option<Running> {
    let exe = std::env::current_exe().ok()?;
    let mut child = Command::new(exe)
        .args(std::env::args_os().skip(1))
        .env(ASKED, if run { "run" } else { "look" })
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    let (input, output, errors) = (child.stdin.take()?, child.stdout.take()?, child.stderr.take()?);
    let held = Arc::new(Mutex::new(Some(child)));
    let mine = held.clone();
    std::thread::spawn(move || {
        let text = program.to_string();
        std::thread::spawn(move || {
            let mut input = input;
            let _ = input.write_all(text.as_bytes());
        });
        let said = std::thread::spawn(move || all_of(errors));
        let out = all_of(output);
        let said = said.join().unwrap_or_default();
        let was = mine.lock().ok().and_then(|mut c| c.take());
        let Some(mut child) = was else { return done(None) };
        let _ = child.wait();
        done(Some(answer(&out, &said, &program)));
    });
    Some(Running(held))
}

/// The same with no `[Comptime]` method, and wait for it; `None` where it took
/// longer than `wait`.
pub fn now(program: Json, wait: Duration) -> Option<Found> {
    let (tx, rx) = std::sync::mpsc::channel();
    let running = start(program, false, move |f| {
        let _ = tx.send(f);
    })?;
    let found = rx.recv_timeout(wait).ok().flatten();
    running.stop();
    found
}

fn all_of(mut from: impl Read) -> String {
    let mut b = Vec::new();
    let _ = from.read_to_end(&mut b);
    String::from_utf8_lossy(&b).into_owned()
}

fn files_of(program: &Json) -> Vec<(String, String)> {
    let text = |j: &Json| j.str().unwrap_or_default().to_string();
    program.at("files").list().iter().filter_map(|f| Some((text(f.list().first()?), text(f.list().get(1)?)))).collect()
}

fn answer(out: &str, said: &str, program: &Json) -> Found {
    let last = out.rfind(CHECKED).and_then(|i| Json::read(&out[i + CHECKED.len()..]).ok());
    let Some(last) = last else {
        // (A method that has no end, or a fault: which, it has said.)
        return Found { mistakes: vec![newbf_comptime::ended(&files_of(program), said)], known: false };
    };
    let mistake = |m: &Json| Mistake {
        file: m.at("file").str().unwrap_or_default().to_string(),
        line: m.at("line").num().unwrap_or(1) as usize,
        column: m.at("column").num().unwrap_or(1) as usize,
        message: m.at("message").str().unwrap_or_default().to_string(),
        warning: m.at("warning").is_true(),
    };
    Found { mistakes: last.at("mistakes").list().iter().map(mistake).collect(), known: last.at("known").is_true() }
}

/// If this process is one that was started for a check, make it.
pub fn asked() -> Option<i32> {
    let run = std::env::var(ASKED).ok()? == "run";
    // (Whoever asked may be gone.)
    std::thread::spawn(|| {
        std::thread::sleep(ALL);
        std::process::exit(3);
    });
    let program = Json::read(&all_of(std::io::stdin())).ok()?;
    let files = files_of(&program);
    let number = |j: &Json| j.num().unwrap_or(0) as u16;
    let of: Vec<_> = program.at("of").list().iter().enumerate().map(|(i, p)| (newbf_lexer::FileId(i as u32), number(p))).collect();
    let needs: Vec<Vec<u16>> = program.at("needs").list().iter().map(|n| n.list().iter().map(number).collect()).collect();
    let names: Vec<Names> = program.at("names").list().iter().map(|n| Names::of(n.list().iter().filter_map(Json::str))).collect();
    let named: Vec<_> = of.iter().filter_map(|(f, p)| Some((*f, names.get(usize::from(*p))?.clone()))).collect();
    newbf_runtime::limit_comptime(COMPTIME);
    let made = crate::on_a_big_stack(move || {
        newbf_sema::set_projects(&of, &needs);
        set_names(names.first().cloned(), named);
        newbf_comptime::check_as(&files, run)
    });
    let Some((mistakes, known)) = made else { return Some(1) };
    let mistakes = mistakes.into_iter().map(|m| {
        let (line, column) = (m.line.into(), m.column.into());
        map([("file", m.file.into()), ("line", line), ("column", column), ("message", m.message.into()), ("warning", m.warning.into())])
    });
    let all = map([("mistakes", mistakes.collect::<Vec<Json>>().into()), ("known", known.into())]);
    print!("{CHECKED}{all}");
    let _ = std::io::stdout().flush();
    Some(0)
}
