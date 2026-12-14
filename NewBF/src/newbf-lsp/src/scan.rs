//! What a place in a half-written text is in: which brackets are open there,
//! and whether it is in a comment or a string.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Paren,
    Bracket,
    Brace,
    /// The `{` of `$"… {x} …"`.
    Hole,
}

/// A bracket that is open.
#[derive(Clone, Copy, Debug)]
pub struct Open {
    pub kind: Kind,
    /// Its byte.
    pub at: usize,
    /// The commas in it so far, and the byte after the last of them.
    pub commas: usize,
    pub from: usize,
}

pub struct Before {
    pub open: Vec<Open>,
    /// It is in a comment, a string, a character or a `#` line.
    pub quiet: bool,
}

/// A string with holes that is not at its end.
struct Text {
    /// How many brackets were open before it.
    deep: usize,
    verbatim: bool,
    triple: bool,
}

impl Before {
    /// Whether declarations stand here: in the braces of a type or of a
    /// namespace, or in none.
    pub fn among(&self, src: &str) -> bool {
        let Some(o) = self.open.last() else { return true };
        if o.kind != Kind::Brace {
            return false;
        }
        let head = &src[..o.at];
        let head = &head[head.rfind([';', '{', '}']).map_or(0, |i| i + 1)..];
        let code = head.lines().map(|l| l.split("//").next().unwrap_or(""));
        let words = ["class", "struct", "interface", "enum", "extension", "namespace"];
        code.flat_map(|l| l.split(|c: char| !c.is_alphanumeric() && c != '_')).any(|w| words.contains(&w)) && !head.trim_end().ends_with(')')
    }
}

/// What the byte `at` of `src` is in.
pub fn before(src: &str, at: usize) -> Before {
    let b = src.as_bytes();
    let end = at.min(b.len());
    let mut open: Vec<Open> = Vec::new();
    let mut texts: Vec<Text> = Vec::new();
    let mut i = 0;
    let quiet = |open: Vec<Open>| Before { open, quiet: true };
    let is = |i: usize, s: &str| b[i..].starts_with(s.as_bytes());
    while i < end {
        let c = b[i];
        match c {
            b'/' if is(i, "//") => {
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
                if i >= end {
                    return quiet(open);
                }
            }
            b'/' if is(i, "/*") => {
                let mut deep = 0;
                while i < b.len() {
                    if is(i, "/*") {
                        (deep, i) = (deep + 1, i + 2);
                    } else if is(i, "*/") {
                        (deep, i) = (deep - 1, i + 2);
                        if deep == 0 {
                            break;
                        }
                    } else {
                        i += 1;
                    }
                }
                if i > end || deep > 0 {
                    return quiet(open);
                }
            }
            b'#' if src[..i].rsplit('\n').next().is_some_and(|l| l.trim().is_empty()) => {
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
                if i >= end {
                    return quiet(open);
                }
            }
            b'\'' => {
                i = past(b, i + 1, b'\'', false);
                if i > end || i == end && b[i - 1] != b'\'' {
                    return quiet(open);
                }
            }
            b'"' | b'$' | b'@' => {
                let marks = b[i..].iter().take_while(|c| matches!(c, b'$' | b'@')).count();
                if b.get(i + marks) != Some(&b'"') {
                    i += marks.max(1);
                    continue;
                }
                let holes = b[i..i + marks].contains(&b'$');
                let verbatim = b[i..i + marks].contains(&b'@');
                let triple = is(i + marks, "\"\"\"");
                let from = i + marks + if triple { 3 } else { 1 };
                if holes {
                    let t = Text { deep: open.len(), verbatim, triple };
                    match string(b, from, &t, end) {
                        Some((to, hole)) => {
                            if hole {
                                open.push(Open { kind: Kind::Hole, at: to - 1, commas: 0, from: to });
                                texts.push(t);
                            }
                            i = to;
                        }
                        None => return quiet(open),
                    }
                } else {
                    i = if triple { src[from..].find("\"\"\"").map_or(b.len() + 1, |k| from + k + 3) } else { past(b, from, b'"', verbatim) };
                    if i > end || i == end && b[i - 1] != b'"' {
                        return quiet(open);
                    }
                }
            }
            b'(' | b'[' | b'{' => {
                let kind = [Kind::Paren, Kind::Bracket, Kind::Brace][usize::from(c == b'[') + 2 * usize::from(c == b'{')];
                i += 1;
                open.push(Open { kind, at: i - 1, commas: 0, from: i });
            }
            b')' | b']' => {
                let kind = if c == b')' { Kind::Paren } else { Kind::Bracket };
                // (What is open in between is so by mistake.)
                if let Some(k) = open.iter().rposition(|o| o.kind == kind || matches!(o.kind, Kind::Brace | Kind::Hole))
                    && open[k].kind == kind
                {
                    open.truncate(k);
                }
                i += 1;
            }
            b'}' => {
                i += 1;
                let Some(k) = open.iter().rposition(|o| matches!(o.kind, Kind::Brace | Kind::Hole)) else { continue };
                let kind = open[k].kind;
                open.truncate(k);
                if kind == Kind::Hole
                    && let Some(t) = texts.pop()
                {
                    match string(b, i, &t, end) {
                        Some((to, hole)) => {
                            if hole {
                                open.push(Open { kind: Kind::Hole, at: to - 1, commas: 0, from: to });
                                texts.push(t);
                            }
                            i = to;
                        }
                        None => return quiet(open),
                    }
                }
            }
            b',' | b';' => {
                i += 1;
                if let Some(o) = open.last_mut() {
                    o.commas = if c == b',' { o.commas + 1 } else { 0 };
                    o.from = i;
                }
            }
            b'\n' => {
                i += 1;
                // A string ends with its line, if nobody ended it.
                while texts.last().is_some_and(|t| !t.verbatim && !t.triple) {
                    if let Some(t) = texts.pop() {
                        open.truncate(t.deep);
                    }
                }
            }
            _ => i += 1,
        }
    }
    Before { open, quiet: false }
}

/// The byte after the `end` of what began before `i`, or that of the line's
/// end.
fn past(b: &[u8], mut i: usize, end: u8, verbatim: bool) -> usize {
    while i < b.len() {
        match b[i] {
            b'\\' if !verbatim => i += 1,
            c if c == end && verbatim && b.get(i + 1) == Some(&end) => i += 1,
            c if c == end => return i + 1,
            b'\n' if !verbatim => return i,
            _ => {}
        }
        i += 1;
    }
    b.len() + usize::from(verbatim)
}

/// From `i` in a string with holes: the byte after its end, or after the `{`
/// of the next hole. `None`: the byte `end` is before that.
fn string(b: &[u8], mut i: usize, t: &Text, end: usize) -> Option<(usize, bool)> {
    while i < end {
        match b[i] {
            b'{' if b.get(i + 1) == Some(&b'{') => i += 1,
            b'{' => return Some((i + 1, true)),
            b'\\' if !t.verbatim && !t.triple => i += 1,
            b'"' if t.triple => {
                if b[i..].starts_with(b"\"\"\"") {
                    return (i + 3 <= end).then_some((i + 3, false));
                }
            }
            b'"' if t.verbatim && b.get(i + 1) == Some(&b'"') => i += 1,
            b'"' => return Some((i + 1, false)),
            b'\n' if !t.verbatim && !t.triple => return Some((i, false)),
            _ => {}
        }
        i += 1;
    }
    None
}

/// Whether `src` is so deep in brackets, or has so long a row of words that
/// each stand before the next, that reading it needs more room than there is.
pub fn too_deep(src: &str) -> Option<usize> {
    let mut open = 0usize;
    let mut row = 0usize;
    for (i, c) in src.bytes().enumerate() {
        match c {
            b'(' | b'[' | b'{' => open += 1,
            b')' | b']' | b'}' => open = open.saturating_sub(1),
            _ => {}
        }
        match c {
            b'!' | b'-' | b'~' | b'&' | b'*' | b'+' => row += 1,
            b' ' => {}
            _ => row = 0,
        }
        if open > 3000 || row > 10_000 {
            return Some(i);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The brackets open at `|`, or `quiet`.
    fn at(s: &str) -> String {
        let i = s.find('|').unwrap();
        let b = before(&s.replacen('|', "", 1), i);
        if b.quiet {
            return "quiet".into();
        }
        b.open.iter().map(|o| format!("{}{}", ["(", "[", "{", "$"][o.kind as usize], o.commas)).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn brackets() {
        assert_eq!(at("a { f(1, g(2), x[3, |"), "{0 (2 [1");
        assert_eq!(at("a { f(1); |"), "{0");
        assert_eq!(at("f(')', \"(\", @\"\\\", |)"), "(3");
        assert_eq!(at("f(1 } |"), "(0");
        assert_eq!(at("{ f(a; } |"), "");
    }

    #[test]
    fn comments_and_strings() {
        for s in ["// a |", "/* a /* b */ | */", "/* |", "\"a|\"", "'|'", "\"a|", "@\"a\\\"\"|\"", "\"\"\"a \" |\"\"\"", "\t#if |A\nx", "$\"a|{b}\"", "$\"{b}|\""] {
            assert_eq!(at(s), "quiet", "{s}");
        }
        for s in ["// a\n|", "/* a /* b */ */|", "\"a\"|", "'a'|", "\"a\n|", "@\"a\\\"|", "\"\"\"a\"\"\"|", "#if A\n|", "$\"{{a}}{b}\"|", "a = '\\''|", "/// a\r\n|"] {
            assert_eq!(at(s), "", "{s}");
        }
    }

    #[test]
    fn holes() {
        assert_eq!(at("f($\"a{{ {b.|} c\")"), "(0 $0");
        assert_eq!(at("f($\"a{x} {g(1, |"), "(0 $0 (1");
        assert_eq!(at("f($\"a{x}\", |"), "(1");
        assert_eq!(at("$\"{f(\"a\")|}\""), "$0");
        assert_eq!(at("{ $\"{a(\n |"), "{0");
    }

    #[test]
    fn deep_texts() {
        assert!(too_deep(&"(".repeat(100_000)).is_some());
        assert!(too_deep(&"!".repeat(100_000)).is_some());
        assert!(too_deep(&format!("a{}", " ".repeat(100_000))).is_none());
        assert!(too_deep(&"f(a); ".repeat(100_000)).is_none());
    }
}
