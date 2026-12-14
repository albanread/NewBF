//! Conditional-compilation preprocessing.
//!
//! The lexer emits each `#…` directive line as a single `PreprocLine`
//! trivia token. This pass walks the lexed token stream, tracks the
//! `#if`/`#elif`/`#else`/`#endif` nesting, evaluates the conditions
//! against the names that are defined (`names.rs`), and **drops the tokens
//! that fall in inactive branches** before the parser sees them.
//!
//! N49: what upstream's `BfParser::HandlePreprocessor` says of a directive
//! that is wrong, this says too, where it does and not where it does not (in
//! text that is left out only `#if` and its kin are read); and [`live`] gives
//! the text with nothing in it that is left out, and no directive. Every pass
//! that writes a text anew and reads it again has that one, so what it reads
//! does not depend on names any more.

use std::borrow::Cow;

use newbf_lexer::{FileId, Span, Token, TokenKind, lex};

use crate::names::{Known, Names, names_of};
use crate::parser::Diagnostic;

/// What was wrong with the directives of a file, and what they only warn of.
#[derive(Default)]
pub(crate) struct Said {
    pub errors: Vec<Diagnostic>,
    pub warnings: Vec<Diagnostic>,
}

/// One `#if`/`#elif`/`#else` nesting level.
struct Frame {
    /// Whether tokens at this level are currently kept.
    active: bool,
    /// Whether any branch of this `#if` chain has been taken yet.
    any_taken: bool,
    /// Where it begins.
    at: Span,
}

/// `toks` (a full lexed stream, trivia included) without the tokens that
/// conditional compilation leaves out. `gone` is called for each of those, and
/// for the trivia and the directives that need not stay.
pub(crate) fn preprocess(src: &str, mut toks: Vec<Token>, names: impl FnOnce() -> Names, mut gone: impl FnMut(Span)) -> (Vec<Token>, Said) {
    let mut p = Pass { src, said: Said::default(), frames: Vec::new() };
    if !toks.iter().any(|t| t.kind == TokenKind::PreprocLine) {
        return (toks, p.said);
    }
    let mut known = Known::new(names());
    toks.retain(|t| {
        if t.kind == TokenKind::PreprocLine {
            p.directive(t.span, &mut known);
            gone(t.span);
            // It is trivia; the parser skips it, and the formatter has it.
            return true;
        }
        let live = p.active();
        if !live && t.kind != TokenKind::Whitespace {
            gone(t.span);
        }
        live || t.kind == TokenKind::Eof || t.kind.is_trivia()
    });
    // (Upstream warns of the last one alone.)
    if let Some(f) = p.frames.last() {
        p.said.warnings.push(Diagnostic { span: f.at, message: "this `#if` has no `#endif`".into() });
    }
    (toks, p.said)
}

/// A text as it is compiled.
pub struct Live<'a> {
    /// The text with blanks for what `#if` leaves out and for the directives:
    /// each byte, and each line, is where it was.
    pub text: Cow<'a, str>,
    /// What cannot be read of the directives. ([`crate::parse_file`] tells it too.)
    pub errors: Vec<Diagnostic>,
    /// `#warning`, and an `#if` without its `#endif`.
    pub warnings: Vec<Diagnostic>,
}

/// `src`, the text of `file`, as it is compiled.
pub fn live(src: &str, file: FileId) -> Live<'_> {
    live_as(src, file, || names_of(file))
}

/// The same with the names given: of a text that is not a file, as one that a
/// `[Comptime]` method writes.
pub fn live_as(src: &str, file: FileId, names: impl FnOnce() -> Names) -> Live<'_> {
    if !src.contains('#') {
        return Live { text: Cow::Borrowed(src), errors: Vec::new(), warnings: Vec::new() };
    }
    let mut gone: Vec<Span> = Vec::new();
    let (_, said) = preprocess(src, lex(src, file), names, |s| gone.push(s));
    let text = if gone.is_empty() {
        Cow::Borrowed(src)
    } else {
        let mut out = String::with_capacity(src.len());
        let mut from = 0;
        for s in gone {
            out.push_str(&src[from..s.lo as usize]);
            out.extend(src[s.lo as usize..s.hi as usize].bytes().map(|b| if matches!(b, b'\n' | b'\r') { b as char } else { ' ' }));
            from = s.hi as usize;
        }
        out.push_str(&src[from..]);
        Cow::Owned(out)
    };
    Live { text, errors: said.errors, warnings: said.warnings }
}

struct Pass<'a> {
    src: &'a str,
    said: Said,
    frames: Vec<Frame>,
}

impl Pass<'_> {
    fn active(&self) -> bool {
        self.frames.last().is_none_or(|f| f.active)
    }

    fn fail(&mut self, span: Span, message: impl Into<String>) {
        self.said.errors.push(Diagnostic { span, message: message.into() });
    }

    fn directive(&mut self, line: Span, known: &mut Known) {
        let text = line.text(self.src).trim_end();
        let at = Span { hi: line.lo + text.len() as u32, ..line };
        let was_active = self.active();
        let (dir, rest) = split(text);
        let arg = Span { lo: line.lo + rest as u32, ..at };
        // Its words, without comments, and without the `\` before another line of it.
        let word = |t: &Token| !t.kind.is_trivia() && t.kind != TokenKind::Eof && t.span.text(&text[rest..]) != "\\";
        let words: Vec<Token> = lex(&text[rest..], line.file).into_iter().filter(word).collect();
        if was_active {
            let before = &self.src[..line.lo as usize];
            let from = before.rfind('\n').map_or(0, |i| i + 1);
            // (The mark of UTF-8 at the start of a file is nothing.)
            if !before[from..].trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}').is_empty() {
                self.fail(at, "a directive has to be the first on its line");
            }
            if dir.is_empty() {
                return self.fail(at, "`#` without a directive");
            }
        }
        // What has to come after it, if it is looked at: one thing, something,
        // nothing, or anything.
        enum After {
            Name,
            Some(&'static str),
            Nothing,
            Any,
        }
        let after = match dir {
            "if" => {
                let cond = was_active && self.condition(arg, &words, known);
                self.frames.push(Frame { active: cond, any_taken: cond, at });
                After::Some("a condition")
            }
            "elif" | "else" => {
                let Some(top) = self.frames.pop() else {
                    self.fail(at, format!("`#{dir}` without an `#if`"));
                    return;
                };
                let parent = self.active();
                let open = parent && !top.any_taken;
                let cond = open && (dir == "else" || self.condition(arg, &words, known));
                self.frames.push(Frame { active: cond, any_taken: top.any_taken || cond, at: top.at });
                // (One that leaves text out that was left out is not looked at.)
                if !was_active && !cond {
                    return;
                }
                if dir == "else" { After::Nothing } else { After::Some("a condition") }
            }
            "endif" => {
                if self.frames.pop().is_none() {
                    return self.fail(at, "`#endif` without an `#if`");
                }
                if !was_active && !self.active() {
                    return;
                }
                After::Nothing
            }
            _ if !was_active => return,
            "define" | "undef" => {
                if let Some(w) = words.first() {
                    known.set(w.span.text(&text[rest..]), dir == "define");
                }
                After::Name
            }
            "error" if !words.is_empty() => return self.fail(at, text[rest..].trim()),
            "warning" if !words.is_empty() => {
                self.said.warnings.push(Diagnostic { span: at, message: text[rest..].trim().to_string() });
                return;
            }
            "error" | "warning" => After::Some("what it says"),
            "region" => After::Some("a name"),
            "pragma" => After::Some("what it is about"),
            "endregion" => After::Any,
            "unwarn" => After::Nothing,
            _ => return self.fail(at, format!("there is no directive `#{dir}`")),
        };
        match after {
            After::Name if words.is_empty() => self.fail(at, format!("`#{dir}` has to have a name after it")),
            After::Name if words.len() > 1 => self.fail(arg, format!("`#{dir}` takes one name")),
            After::Some(what) if words.is_empty() => self.fail(at, format!("`#{dir}` has to have {what} after it")),
            After::Nothing if !words.is_empty() => self.fail(arg, format!("nothing comes after `#{dir}`")),
            _ => {}
        }
    }

    /// Whether the condition `words`, at `at`, holds. One that cannot be read
    /// does not.
    fn condition(&mut self, at: Span, words: &[Token], known: &Known) -> bool {
        if words.is_empty() {
            return false;
        }
        let mut c = Condition { src: at.text(self.src), words, pos: 0, known };
        let wrong = match c.or() {
            Ok(v) if c.pos == words.len() => return v,
            Ok(_) | Err(()) => words.get(c.pos).map_or(Span { lo: at.hi, ..at }, |w| Span { lo: at.lo + w.span.lo, hi: at.lo + w.span.hi, ..at }),
        };
        self.fail(wrong, "this cannot be read as a condition: names, `true`, `false`, `!`, `&&`, `||` and parentheses are what `#if` knows");
        false
    }
}

/// The directive of a line that begins with `#`, and where what is after it
/// begins.
fn split(line: &str) -> (&str, usize) {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let from = line.find(word).unwrap_or(line.len());
    let to = line[from..].find(|c| !word(c)).map_or(line.len(), |n| from + n);
    (&line[from..to], to)
}

struct Condition<'a> {
    src: &'a str,
    words: &'a [Token],
    pos: usize,
    known: &'a Known,
}

impl Condition<'_> {
    fn eat(&mut self, what: &str) -> bool {
        let there = self.words.get(self.pos).is_some_and(|w| w.span.text(self.src) == what);
        self.pos += usize::from(there);
        there
    }

    fn or(&mut self) -> Result<bool, ()> {
        let mut v = self.and()?;
        while self.eat("||") {
            v |= self.and()?;
        }
        Ok(v)
    }

    fn and(&mut self) -> Result<bool, ()> {
        let mut v = self.one()?;
        while self.eat("&&") {
            v &= self.one()?;
        }
        Ok(v)
    }

    fn one(&mut self) -> Result<bool, ()> {
        // (Not by calling itself: a line may have any number of them.)
        let mut not = false;
        while self.eat("!") {
            not = !not;
        }
        if self.eat("(") {
            let v = if self.pos < 256 { self.or()? } else { return Err(()) };
            return if self.eat(")") { Ok(v != not) } else { Err(()) };
        }
        if self.eat("true") {
            return Ok(!not);
        }
        if self.eat("false") {
            return Ok(not);
        }
        match self.words.get(self.pos) {
            Some(w) if w.kind == TokenKind::Ident => {
                self.pos += 1;
                Ok(self.known.has(w.span.text(self.src)) != not)
            }
            _ => Err(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const F: FileId = FileId(0);

    fn holds(cond: &str, names: &[&str]) -> Result<bool, u32> {
        let src = format!("#if {cond}\nyes\n#endif");
        let l = live_as(&src, F, || Names::of(names));
        match l.errors.first() {
            Some(e) => Err(e.span.lo + 1),
            None => Ok(l.text.contains("yes")),
        }
    }

    #[test]
    fn conditions() {
        let holds = |c: &str| holds(c, &["DEBUG", "WIN"]);
        for yes in ["DEBUG", "!RELEASE", "DEBUG && WIN", "DEBUG || LINUX", "(DEBUG || LINUX) && WIN", "true", "!!DEBUG", "DEBUG // note", "(DEBUG)&&!/* not */LINUX", "WIN || DEBUG && LINUX"] {
            assert_eq!(holds(yes), Ok(true), "{yes}");
        }
        for no in ["RELEASE", "DEBUG && LINUX", "false", "!(DEBUG || LINUX)"] {
            assert_eq!(holds(no), Ok(false), "{no}");
        }
        // Where it is wrong: the column.
        for (bad, at) in [("DEBUG == 1", 11), ("1", 5), ("DEBUG WIN", 11), ("(DEBUG", 11), ("DEBUG &&", 13), ("A.B", 6), ("", 1)] {
            assert_eq!(holds(bad), Err(at), "{bad}");
        }
        assert!(holds(&"(".repeat(100_000)).is_err());
        assert_eq!(holds(&format!("{}DEBUG", "!".repeat(100_000))), Ok(true));
    }

    /// What of the lines of `src` is compiled, the lines put together.
    fn kept(src: &str, names: &[&str]) -> String {
        let l = live_as(src, F, || Names::of(names));
        assert_eq!(l.text.len(), src.len());
        assert_eq!(l.text.matches('\n').count(), src.matches('\n').count());
        l.text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn branches() {
        let chain = "#if A\na\n#elif B\nb\n#else\nc\n#endif\nd";
        assert_eq!(kept(chain, &[]), "c d");
        assert_eq!(kept(chain, &["A", "B"]), "a d");
        assert_eq!(kept(chain, &["B"]), "b d");
        // Inner `#if true` must not bring back what is in a dead outer one.
        assert_eq!(kept("#if FOO\n#if true\na\n#else\nb\n#endif\n#else\nc\n#endif\nd", &[]), "c d");
        // A file's own; those in a dead branch are none.
        assert_eq!(kept("#define X\n#if X\na\n#undef X\n#endif\n#if X\nb\n#endif", &[]), "a");
        assert_eq!(kept("#undef A\n#if A\n#define B\n#endif\n#if B\nb\n#else\nc\n#endif", &["A"]), "c");
        assert_eq!(kept("#undef BF_LITTLE_ENDIAN\n#if !BF_LITTLE_ENDIAN\na\n#endif", &[]), "a");
        // What is no code, and text of more than ASCII.
        assert_eq!(kept("#if A\n /* é\n#endif\n*/ don't \"ü\n#endif\nd // e", &[]), "d // e");
        assert_eq!(kept("s = \"\"\"\n#if A\n\"\"\";", &[]), "s = \"\"\" #if A \"\"\";");
        assert_eq!(kept("#if A && \\\n B\na\n#endif", &["A", "B"]), "a");
    }

    fn said(src: &str) -> Vec<String> {
        let l = live_as(src, F, Names::default);
        let of = |d: &Diagnostic, w: &str| format!("{}{w} {}", src[..d.span.lo as usize].matches('\n').count() + 1, d.message);
        l.errors.iter().map(|d| of(d, "")).chain(l.warnings.iter().map(|d| of(d, "w"))).collect()
    }

    #[test]
    fn what_is_wrong_as_upstream_says_it() {
        assert_eq!(said("#else\n#elif A\n#endif"), ["1 `#else` without an `#if`", "2 `#elif` without an `#if`", "3 `#endif` without an `#if`"]);
        assert_eq!(said("#if true\n#if true\na"), ["2w this `#if` has no `#endif`"]);
        assert_eq!(said("#error no  luck\n#warning mind"), ["1 no  luck", "2w mind"]);
        assert_eq!(said("#ifdef A\n#"), ["1 there is no directive `#ifdef`", "2 `#` without a directive"]);
        assert_eq!(said("#if true\n#endif A\na #region b"), ["2 nothing comes after `#endif`", "3 a directive has to be the first on its line"]);
        assert_eq!(said("#define\n#define A 1\n#region\n#endregion x\n#pragma warning disable 1\n#unwarn"), [
            "1 `#define` has to have a name after it",
            "2 `#define` takes one name",
            "3 `#region` has to have a name after it",
        ]);
        // Nothing but `#if` and its kin is read in what is left out.
        assert!(said("#if false\n#error no\n#foo\n#if 1\n#endif x\n#elif\n#else\n#endif").is_empty());
        // A second `#else` is never taken, and never told.
        assert_eq!(kept("#if A\na\n#else\nb\n#else\nc\n#endif", &[]), "b");
    }

    /// The tokens that the parser has are those of [`live`].
    #[test]
    fn the_parser_reads_what_live_gives() {
        let src = "#if DEBUG\nclass A {}\n#else\nclass B {}\n#endif";
        let (unit, diags) = crate::parse_file(src, F);
        assert!(diags.is_empty() && unit.items.len() == 1);
        let text = live(src, F).text;
        assert_eq!(text.trim(), "class A {}");
        assert_eq!(crate::parse_file(&text, F).0, unit);
    }
}
