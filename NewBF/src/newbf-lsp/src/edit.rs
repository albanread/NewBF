//! A text that is being written, made one that can be read: a name is put
//! where the caret is, and what is open there is closed.

use newbf_lexer::{FileId, TokenKind};
use newbf_sema::ask::{Text, is_word, word_at};

use crate::scan::{Before, Kind, before};

/// The end of the name that is put at the caret: nobody has one like it.
const MARK: &str = "nbcaret";

pub struct Caret {
    /// The name that is there, all of it.
    pub lo: u32,
    pub hi: u32,
    /// As much of it as is before the caret.
    pub word: String,
    pub before: Before,
}

/// The name at the byte `at`, or where one would be; `None` in a comment, a
/// string or a number. `id` is that of the file.
pub fn caret(src: &str, id: u32, at: u32) -> Option<Caret> {
    let before = opened(src, id, at);
    if before.quiet {
        return None;
    }
    let (lo, hi) = word_at(src, at).unwrap_or((at, at));
    let left = &src[..lo as usize];
    // (`12`, `0x`, `1.`)
    let digits = left.trim_end_matches('.').chars().rev().take_while(|c| is_word(*c)).last().is_some_and(|c| c.is_ascii_digit());
    if digits && (!left.ends_with('.') || left.ends_with('.') && !left.ends_with("..")) || src[..at as usize].ends_with(|c: char| c.is_ascii_digit()) && lo == at {
        return None;
    }
    Some(Caret { lo, hi, word: src[lo as usize..at as usize].to_string(), before })
}

/// What is before the byte `at`. (N49: a bracket that `#if` leaves out is none.)
pub fn opened(src: &str, id: u32, at: u32) -> Before {
    let live = newbf_parser::live(src, FileId(id)).text;
    let mut b = before(&live, at as usize);
    // (In a directive itself there is nothing to ask.)
    let line = src[..at as usize].rfind('\n').map_or(0, |i| i + 1)..at as usize;
    b.quiet |= src[line.clone()].trim_start().starts_with('#') && live[line].trim().is_empty();
    b
}

/// `src` with a name at the caret that stands for the one being written, read
/// in the way that has the least wrong with it.
pub fn whole(name: &str, id: u32, src: &str, c: &Caret) -> Text {
    let lo = c.lo as usize;
    let word = if c.word.is_empty() { MARK.to_string() } else { format!("{}{MARK}", c.word) };
    repaired(name, id, &src[..lo], &word, &src[c.hi as usize..], &c.before)
}

/// `head` + `word` + something + `rest`.
pub fn repaired(name: &str, id: u32, head: &str, word: &str, rest: &str, b: &Before) -> Text {
    // What closes the brackets that are open: those in the hole of a string,
    // the hole, and those around the string.
    let mut close = Vec::new();
    let mut text = String::new();
    for o in b.open.iter().rev() {
        match o.kind {
            Kind::Paren => text.push(')'),
            Kind::Bracket => text.push(']'),
            Kind::Brace => break,
            Kind::Hole => {
                text.push('}');
                close.push(text.clone());
                // (The string's end is there, or is not.)
                text.push('"');
            }
        }
        if o.kind != Kind::Hole {
            close.push(text.clone());
        }
    }
    let row = rest.split('\n').next().unwrap_or("").trim();
    let row = if row.starts_with("//") || row.starts_with("/*") && !row.contains("*/") { "" } else { row };
    let next = newbf_lexer::lex(rest.get(..rest.len().min(4000)).unwrap_or(rest), FileId(0))
        .into_iter()
        .find(|t| !matches!(t.kind, TokenKind::Whitespace | TokenKind::LineComment | TokenKind::DocComment | TokenKind::BlockComment | TokenKind::PreprocLine));
    let starts = next.is_none_or(|t| {
        matches!(t.kind, TokenKind::Ident | TokenKind::Keyword(_) | TokenKind::RBrace | TokenKind::Int | TokenKind::Str | TokenKind::InterpStr | TokenKind::LParen | TokenKind::LBracket)
    });
    let mut ways: Vec<String> = Vec::new();
    let all = close.last().cloned().unwrap_or_default();
    let new = row.is_empty() && starts;
    // (On a line of its own, what follows is another statement.)
    if new {
        ways.push(format!("{all};"));
    } else {
        ways.push(String::new());
    }
    ways.extend(close.iter().cloned());
    ways.extend(close.iter().map(|c| format!("{c};")));
    ways.extend([format!("{all};"), format!("{all}:"), format!("{all} {{}}"), format!("{all} => 0;"), String::new(), " nb;".into(), "() {}".into()]);
    let mut best: Option<Text> = None;
    let mut tried: Vec<&String> = Vec::new();
    for w in &ways {
        if tried.contains(&w) {
            continue;
        }
        tried.push(w);
        let t = Text::read(name.to_string(), format!("{head}{word}{w}{rest}"), id);
        let wrong = t.unread.len();
        if best.as_ref().is_none_or(|b| wrong < b.unread.len()) {
            best = Some(t);
        }
        if wrong == 0 {
            break;
        }
    }
    best.unwrap_or_else(|| Text::read(name.to_string(), format!("{head}{word}{rest}"), id))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is made of the text with the caret at `|`.
    fn made(s: &str) -> String {
        let at = s.find('|').unwrap();
        let src = s.replacen('|', "", 1);
        let c = caret(&src, 1, at as u32).unwrap();
        let t = whole("a.bf", 1, &src, &c);
        assert!(t.unread.is_empty(), "{}: {:?}", t.src, t.unread);
        t.src
    }

    fn body(s: &str) -> String {
        let all = made(&format!("class A {{ void B() {{\n{s}\n}} }}"));
        all.lines().skip(1).take(s.lines().count()).collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn what_is_open_is_closed() {
        assert_eq!(body("s.|"), "s.nbcaret;");
        assert_eq!(body("s.ab|\nc = 1;"), "s.abnbcaret;\nc = 1;");
        assert_eq!(body("s.a|b;"), "s.anbcaret;");
        assert_eq!(body("f(g(s.|\nc = 1;"), "f(g(s.nbcaret));\nc = 1;");
        assert_eq!(body("f(s.|, 3);"), "f(s.nbcaret, 3);");
        assert_eq!(body("let a = new A() { mB = s.| };"), "let a = new A() { mB = s.nbcaret };");
        assert_eq!(body("if (s.|\n{ }"), "if (s.nbcaret)\n{ }");
        assert_eq!(body("s.|\n\t.Trim();"), "s.nbcaret\n\t.Trim();");
        assert_eq!(body("s.| // later\nc = 1;"), "s.nbcaret; // later\nc = 1;");
    }

    #[test]
    fn strings_and_cases() {
        assert_eq!(body("f($\"a{s.|}b\");"), "f($\"a{s.nbcaret}b\");");
        assert_eq!(body("f($\"a{s.|b\");"), "f($\"a{s.nbcaret}\");");
        assert_eq!(body("f($\"a{s.|\nc = 1;"), "f($\"a{s.nbcaret}\");\nc = 1;");
        assert_eq!(body("switch (a) {\ncase .|\n}"), "switch (a) {\ncase .nbcaret:\n}");
        assert_eq!(body("switch (a) {\ncase .|: f();\n}"), "switch (a) {\ncase .nbcaret: f();\n}");
    }

    #[test]
    fn no_name_is_here() {
        for s in ["a = 12|;", "a = 1.|;", "a = 0x|;", "// a|", "\"a|\"", "'a|'"] {
            let at = s.find('|').unwrap() as u32;
            assert!(caret(&s.replacen('|', "", 1), 1, at).is_none(), "{s}");
        }
        for s in ["a12|", "a[0].|", "1..|", "f(2).|", "a1.|", "|"] {
            let at = s.find('|').unwrap() as u32;
            assert!(caret(&s.replacen('|', "", 1), 1, at).is_some(), "{s}");
        }
    }
}
