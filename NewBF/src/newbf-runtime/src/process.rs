//! N46: processes started, waited for and talked to, the seam of the corlib's
//! `SpawnedProcess`. `std::process` does the work; a handle is a leaked box,
//! as a file's.

use std::io::ErrorKind;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

struct Spawned {
    child: Child,
    ended: Option<i64>,
}

/// The exit code; of one that a signal ended 128 more than that, as a shell.
fn code_of(status: ExitStatus) -> i64 {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(s) = status.signal() {
            return 128 + i64::from(s);
        }
    }
    status.code().map_or(-1, i64::from)
}

/// The arguments of a command line: spaces divide them, quotes keep spaces,
/// `\"` within quotes is a quote (upstream's rule on POSIX).
#[cfg_attr(windows, allow(dead_code))]
fn arguments(line: &str) -> Vec<String> {
    let (mut all, mut one, mut quoted) = (Vec::new(), None::<String>, false);
    let mut cs = line.chars().peekable();
    while let Some(c) = cs.next() {
        match c {
            ' ' if !quoted => all.extend(one.take()),
            '"' => {
                quoted = !quoted;
                one.get_or_insert_default();
            }
            '\\' if quoted && cs.peek() == Some(&'"') => one.get_or_insert_default().extend(cs.next()),
            _ => one.get_or_insert_default().push(c),
        }
    }
    all.extend(one);
    all
}

unsafe fn text<'a>(p: *const u8, len: i32) -> Option<&'a str> {
    if len == 0 {
        return Some("");
    }
    if p.is_null() || len < 0 {
        return None;
    }
    core::str::from_utf8(unsafe { core::slice::from_raw_parts(p, len as usize) }).ok()
}

/// What a program writes to a process that has ended is an error of that
/// write, not the program's end.
fn mind_pipes() {
    #[cfg(unix)]
    {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| unsafe {
            let was = libc::signal(libc::SIGPIPE, libc::SIG_IGN);
            if was != libc::SIG_DFL && was != libc::SIG_ERR {
                // (The program had its own.)
                libc::signal(libc::SIGPIPE, was);
            }
        });
    }
}

/// Start `file` with the arguments of the command line `args`, in folder `dir`
/// (empty: this one's), with the variables `env` (each `NAME=value` and a zero;
/// none: this one's). `flags`: 1 its input is a pipe, 2 its output, 4 its
/// errors, 8 a shell runs `file args`, 16 the variables are given. A handle, or
/// an error below zero.
///
/// # Safety
/// Each pointer must have its count of readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_process_start(
    file: *const u8,
    file_len: i32,
    args: *const u8,
    args_len: i32,
    dir: *const u8,
    dir_len: i32,
    env: *const u8,
    env_len: i32,
    flags: i32,
) -> i64 {
    let (Some(file), Some(args), Some(dir), Some(env)) =
        (unsafe { (text(file, file_len), text(args, args_len), text(dir, dir_len), text(env, env_len)) })
    else {
        return -3;
    };
    if file.is_empty() {
        return -1;
    }
    let shell = flags & 8 != 0;
    let mut cmd;
    #[cfg(not(windows))]
    {
        if shell {
            cmd = Command::new("/bin/sh");
            cmd.arg("-c").arg(if args.is_empty() { file.to_string() } else { format!("{file} {args}") });
        } else {
            cmd = Command::new(file);
            cmd.args(arguments(args));
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        if shell {
            cmd = Command::new("cmd");
            cmd.raw_arg(format!("/C {file} {args}"));
        } else {
            cmd = Command::new(file);
            cmd.raw_arg(args);
        }
    }
    if !dir.is_empty() {
        if !std::path::Path::new(dir).is_dir() {
            return -1;
        }
        cmd.current_dir(dir);
    }
    if flags & 16 != 0 {
        cmd.env_clear();
        cmd.envs(env.split('\0').filter_map(|e| e.split_once('=')).filter(|(n, _)| !n.is_empty()));
    }
    let pipe = |on: i32| if flags & on != 0 { Stdio::piped() } else { Stdio::inherit() };
    cmd.stdin(pipe(1)).stdout(pipe(2)).stderr(pipe(4));
    mind_pipes();
    match cmd.spawn() {
        Ok(child) => Box::into_raw(Box::new(Spawned { child, ended: None })) as i64,
        Err(e) if e.kind() == ErrorKind::NotFound => -1,
        Err(e) if e.kind() == ErrorKind::PermissionDenied => -2,
        Err(_) => -3,
    }
}

/// The process's end of a pipe as a file's handle, which the caller closes: 0
/// what it reads, 1 what it writes, 2 its errors. Each is given once; -1 where
/// there is none.
///
/// # Safety
/// `h` must come from `newbf_process_start` and not be freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_process_stream(h: i64, which: i32) -> i64 {
    let Some(p) = (unsafe { (h as *mut Spawned).as_mut() }) else { return -1 };
    #[cfg(unix)]
    use std::os::fd::OwnedFd as Owned;
    #[cfg(windows)]
    use std::os::windows::io::OwnedHandle as Owned;
    let end: Option<Owned> = match which {
        0 => p.child.stdin.take().map(Into::into),
        1 => p.child.stdout.take().map(Into::into),
        _ => p.child.stderr.take().map(Into::into),
    };
    end.map_or(-1, |e| Box::into_raw(Box::new(std::fs::File::from(e))) as i64)
}

/// Wait until the process ends, at most `ms` milliseconds (below zero: as long
/// as it takes): 1 and its exit code, or 0.
///
/// # Safety
/// `h` must come from `newbf_process_start` and not be freed; `code` must be
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_process_wait(h: i64, ms: i32, code: *mut i64) -> i32 {
    let Some(p) = (unsafe { (h as *mut Spawned).as_mut() }) else { return 0 };
    if p.ended.is_none() {
        // (`Child::wait` would close a pipe to its input that nobody took.)
        if ms < 0 && p.child.stdin.is_none() {
            p.ended = p.child.wait().ok().map(code_of);
        } else {
            let until = (ms >= 0).then(|| Instant::now() + Duration::from_millis(ms as u64));
            let mut nap = 200;
            loop {
                match p.child.try_wait() {
                    Ok(Some(s)) => p.ended = Some(code_of(s)),
                    Ok(None) if until.is_none_or(|u| Instant::now() < u) => {
                        std::thread::sleep(Duration::from_micros(nap));
                        nap = (nap * 2).min(10_000);
                        continue;
                    }
                    _ => {}
                }
                break;
            }
        }
    }
    let Some(c) = p.ended else { return 0 };
    if !code.is_null() {
        unsafe { *code = c };
    }
    1
}

/// End the process; 1 where it was running.
///
/// # Safety
/// `h` must come from `newbf_process_start` and not be freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_process_kill(h: i64) -> i32 {
    let Some(p) = (unsafe { (h as *mut Spawned).as_mut() }) else { return 0 };
    i32::from(p.ended.is_none() && p.child.kill().is_ok())
}

/// Its number.
///
/// # Safety
/// `h` must come from `newbf_process_start` and not be freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_process_number(h: i64) -> i64 {
    unsafe { (h as *const Spawned).as_ref() }.map_or(-1, |p| i64::from(p.child.id()))
}

/// Forget the process, which goes on; the pipes that nobody took are closed.
///
/// # Safety
/// `h` must come from `newbf_process_start` and not be used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_process_free(h: i64) {
    if h <= 0 {
        return;
    }
    let mut p = unsafe { Box::from_raw(h as *mut Spawned) };
    drop((p.child.stdin.take(), p.child.stdout.take(), p.child.stderr.take()));
    // One that nobody waited for would stay in the system's list when it ends.
    if p.ended.is_none() && !matches!(p.child.try_wait(), Ok(Some(_))) {
        let _ = std::thread::Builder::new().spawn(move || p.child.wait());
    }
}

/// Whether process `id` is there: 1 yes, 0 no, -1 this system does not say.
#[unsafe(no_mangle)]
pub extern "C" fn newbf_process_there(id: i32) -> i32 {
    #[cfg(unix)]
    {
        if id <= 0 {
            return 0;
        }
        let there = unsafe { libc::kill(id, 0) } == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM);
        i32::from(there)
    }
    #[cfg(not(unix))]
    {
        let _ = id;
        -1
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_command_line_is_divided() {
        let all = super::arguments(r#"-c "tr a-z A-Z; echo \"x y\""  -n a"b c"d "" "#);
        assert_eq!(all, ["-c", r#"tr a-z A-Z; echo "x y""#, "-n", "ab cd", ""]);
    }
}
