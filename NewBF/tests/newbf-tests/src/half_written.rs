//! N47: programs that are half-written, made of whole ones, and what a check
//! of one must do (`src/bin/half_written.rs`, `tests/half_written.rs`).

use newbf_lexer::FileId;

pub struct Case {
    pub what: String,
    pub text: String,
}

/// `each` cuts of `src` and `each` of it without one token.
pub fn cases(src: &str, each: usize) -> Vec<Case> {
    // (The numbers of a small generator: every run has the same cases.)
    let mut seed = src.bytes().fold(0x9E37_79B9u32, |s, b| (s ^ u32::from(b)).wrapping_mul(0x0100_0193)) | 1;
    let mut next = |below: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as usize % below.max(1)
    };
    let at = |lo: usize| format!("line {}", src[..lo].matches('\n').count() + 1);
    // Past the first line, which says what the program is to give.
    let first = src.find('\n').map_or(0, |n| n + 1);
    let counts = |t: &str| !t.trim().is_empty() && !t.starts_with("//") && !t.starts_with("/*");
    let tokens: Vec<_> = newbf_lexer::lex(src, FileId(0)).into_iter().filter(|t| t.span.lo as usize >= first && counts(t.span.text(src))).collect();
    if tokens.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for k in 0..each {
        // Every other cut is after a token, the rest anywhere, also in a text.
        let mut cut = if k % 2 == 0 { tokens[next(tokens.len())].span.hi as usize } else { first + next(src.len() - first) };
        while !src.is_char_boundary(cut) {
            cut -= 1;
        }
        out.push(Case { what: format!("cut off at {}, byte {cut}", at(cut)), text: src[..cut].to_string() });
        let t = tokens[next(tokens.len())].span;
        let (lo, hi) = (t.lo as usize, t.hi as usize);
        out.push(Case { what: format!("without `{}` at {}, byte {lo}", &src[lo..hi], at(lo)), text: format!("{}{}", &src[..lo], &src[hi..]) });
    }
    out
}

/// What is wrong with the check of `src`: a mistake whose place it does not
/// say, or says wrongly.
pub fn check(src: &str, name: &str) -> Vec<String> {
    let all = newbf_comptime::check(&[(name.to_string(), src.to_string())]);
    let there = |m: &newbf_comptime::Mistake| src.split('\n').nth(m.line - 1).is_some_and(|l| m.column >= 1 && m.column <= l.len() + 1);
    let placed = |m: &newbf_comptime::Mistake| m.file == name && there(m) && (m.line, m.column) != (1, 1);
    all.iter().filter(|m| !placed(m)).map(|m| format!("no place: {m}")).collect()
}
