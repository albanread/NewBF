//! N47: the column of an error. What finds one knows a place in a text that
//! the passes before it have written in (notes of types, names told in full),
//! always on the same line: the line is the program's, the column is not. The
//! line as it was read is kept beside the message, and at the end the token
//! that the message is about is found again in the program's own line.

use std::cell::RefCell;

use newbf_lexer::{FileId, Span, lex};

use crate::build::SourceFile;
use crate::fxmap::HashMap;
use crate::lower::LINE_MARK;

/// A line as a pass read it, and where in it.
pub(crate) type Near = (String, usize);

thread_local! {
    static NEAR: RefCell<HashMap<String, Near>> = RefCell::new(HashMap::default());
}

/// The line of `src` that `lo` is on.
pub(crate) fn near(src: &str, lo: u32) -> Option<Near> {
    let lo = lo as usize;
    let before = src.get(..lo)?;
    let mut from = before.rfind('\n').map_or(0, |i| i + 1);
    let mut to = src[lo..].find('\n').map_or(src.len(), |i| lo + i);
    // (Of several lines that a pass wrote as one, the one.)
    if let Some(i) = src[from..lo].rfind(LINE_MARK) {
        let i = from + i;
        from = src[i..lo].find("*/").map_or(i, |n| i + n + 2);
    }
    if let Some(i) = src[lo..to].find(LINE_MARK) {
        to = lo + i;
    }
    Some((src[from..to].to_string(), lo - from))
}

/// Keep where `message` (`file:line: …`) was found.
pub(crate) fn note(message: &str, at: Option<Near>) {
    if let Some(at) = at {
        NEAR.with(|n| {
            n.borrow_mut().entry(message.to_string()).or_insert(at);
        });
    }
}

fn tokens(line: &str) -> Vec<Span> {
    let mut all = lex(line, FileId(0));
    all.retain(|t| {
        let t = t.span.text(line);
        !t.trim().is_empty() && !t.starts_with("//") && !t.starts_with("/*")
    });
    all.into_iter().map(|t| t.span).collect()
}

/// Where in `line` is what is at `at` in `was`, the same with more written in.
fn found_again(line: &str, (was, at): &Near) -> Option<usize> {
    if line == was {
        return Some(*at);
    }
    let (a, b) = (tokens(was), tokens(line));
    if a.is_empty() || b.is_empty() || a.len() * b.len() > 4_000_000 {
        return None;
    }
    // How much of the rest of both lines is alike, from each pair of tokens.
    let w = b.len() + 1;
    let mut alike = vec![0u32; (a.len() + 1) * w];
    let same = |i: usize, j: usize| a[i].text(was) == b[j].text(line);
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            alike[i * w + j] =
                if same(i, j) { alike[(i + 1) * w + j + 1] + 1 } else { alike[(i + 1) * w + j].max(alike[i * w + j + 1]) };
        }
    }
    let want = a.iter().position(|t| t.hi as usize > *at).unwrap_or(a.len() - 1);
    let (mut i, mut j, mut last) = (0, 0, None);
    while i < a.len() && j < b.len() {
        if same(i, j) && alike[i * w + j] == alike[(i + 1) * w + j + 1] + 1 {
            let lo = b[j].lo as usize;
            if i == want {
                return Some(lo + at.saturating_sub(a[i].lo as usize));
            }
            if i > want {
                return Some(lo);
            }
            last = Some(lo);
            (i, j) = (i + 1, j + 1);
        } else if alike[(i + 1) * w + j] >= alike[i * w + j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    last
}

/// For a message without its place: the first name in it that the line has,
/// else where the line begins.
fn by_name(line: &str, message: &str) -> usize {
    let all = tokens(line);
    let named = message.split('`').skip(1).step_by(2).find_map(|n| all.iter().find(|t| t.text(line) == n));
    named.or(all.first()).map_or(line.len() - line.trim_start().len(), |t| t.lo as usize)
}

/// `file:line: …` of each message as `file:line:column: …`, where the file is
/// one of `files`. Columns are bytes, from 1.
pub fn with_columns(messages: &mut [String], files: &[SourceFile<'_>]) {
    let near = NEAR.with(|n| std::mem::take(&mut *n.borrow_mut()));
    for m in messages {
        let of = |f: &&SourceFile<'_>| !f.name.is_empty() && m.strip_prefix(f.name).is_some_and(|r| r.starts_with(':'));
        let Some(f) = files.iter().filter(of).max_by_key(|f| f.name.len()) else { continue };
        let rest = &m[f.name.len() + 1..];
        let Some((line, rest)) = rest.split_once(':') else { continue };
        let Ok(line) = line.parse::<usize>() else { continue };
        if !rest.starts_with(' ') {
            continue;
        }
        let line = line.clamp(1, f.src.matches('\n').count() + 1);
        let text = f.src.split('\n').nth(line - 1).unwrap_or("");
        let at = near.get(m.as_str()).and_then(|n| found_again(text, n)).unwrap_or_else(|| by_name(text, rest));
        *m = format!("{}:{line}:{}:{rest}", f.name, at.min(text.len()) + 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn col(line: &str, was: &str, what: &str) -> usize {
        found_again(line, &(was.to_string(), was.find(what).unwrap())).unwrap()
    }

    #[test]
    fn a_token_is_found_in_the_line_as_written() {
        let line = "\tint a = b.mC + F(x);";
        let was = "\tint a = (/*:Pt*/b).mC + F<int>((/*:int*/x));";
        assert_eq!(col(line, was, "b)"), line.find("b.").unwrap());
        assert_eq!(col(line, was, "mC"), line.find("mC").unwrap());
        assert_eq!(col(line, was, "x)"), line.find('x').unwrap());
        // What was written in: the first after it that the program has.
        assert_eq!(col(line, was, "(/*:Pt"), line.find("b.").unwrap());
        assert_eq!(col(line, line, "F("), line.find("F(").unwrap());
    }

    #[test]
    fn a_line_among_others_made_one() {
        let src = "x; /*@line 3*/ a.b(); /*@line 4*/ c;\n";
        let (text, at) = near(src, src.find("b(").unwrap() as u32).unwrap();
        assert_eq!((text.as_str(), at), (" a.b(); ", 3));
    }
}
