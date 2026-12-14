//! N48: whether the names of a program are found (`newbf_sema::ask`).

use newbf_lexer::{FileId, TokenKind, lex};
use newbf_sema::ask::{Program, Reading, Text, What};

/// Every name of a program, each as `(line, column, name, what is wrong)`.
#[derive(Default, Debug)]
pub struct Names {
    pub all: usize,
    /// The declaration that was found has another name.
    pub wrong: Vec<(usize, usize, String, String)>,
    /// Nothing was found, with the word or the sign before it.
    pub none: Vec<(usize, usize, String, String)>,
    /// The compiler's own: they are declared nowhere.
    pub built_in: usize,
    /// One of several, and it is not known which.
    pub guessed: usize,
}

pub fn read(src: &str, name: &str) -> (Text, Reading) {
    let t = Text::read(name.to_string(), src.to_string(), 0);
    let r = Program { own: &[&t], of: &[], needs: &[] }.read();
    (t, r)
}

/// The words that are a name nowhere, though the lexer has them as one.
const WORDS: &[&str] = &[
    "get", "set", "where", "when", "params", "var", "let", "value", "_", "add", "remove", "not", "mixin", "Self", "comptype", "decltype", "rettype", "alloctype",
    "nameof", "default", "SelfBase", "SelfOuter", "nullable", "void", "dynamic", "event", "global",
];

pub fn names(src: &str, name: &str) -> Names {
    let (t, r) = read(src, name);
    let own = [&t];
    let p = Program { own: &own, of: &[], needs: &[] };
    let mut out = Names::default();
    let tokens: Vec<_> = lex(&t.src, FileId(0)).into_iter().filter(|t| !t.kind.is_trivia()).collect();
    let text = |i: usize| tokens.get(i).map_or("", |k| &t.src[k.span.lo as usize..k.span.hi as usize]);
    for (i, k) in tokens.iter().enumerate() {
        let n = text(i);
        if !matches!(k.kind, TokenKind::Ident) || n.is_empty() {
            continue;
        }
        let (line, column) = (t.src[..k.span.lo as usize].matches('\n').count() + 1, k.span.lo as usize - t.src[..k.span.lo as usize].rfind('\n').map_or(0, |i| i + 1) + 1);
        let found = r.names[0].iter().find(|r| r.lo == k.span.lo);
        if found.is_none() && (WORDS.contains(&n) || i > 0 && text(i - 1) == "[" && matches!(n, "Friend" | "IgnoreErrors" | "NoExtension" | "Inline")) {
            continue;
        }
        out.all += 1;
        let Some(f) = found else {
            let before = if i > 0 { text(i - 1) } else { "" };
            out.none.push((line, column, n.to_string(), before.to_string()));
            continue;
        };
        out.guessed += usize::from(f.guess);
        let Some(at) = f.at else {
            out.built_in += 1;
            continue;
        };
        let declared = &p.file(at.file).expect("a file of it").src[at.lo as usize..at.hi as usize];
        // (`int` is declared as `Int64`, and `[Inline]` may be an `InlineAttribute`.)
        let same = declared == n
            || declared.trim_start_matches('@') == n.trim_start_matches('@')
            || matches!(f.what, What::Prim)
            || n == "Self"
            || declared.strip_suffix("Attribute") == Some(n);
        if !same {
            out.wrong.push((line, column, n.to_string(), format!("{:?} {declared}", f.what)));
        }
    }
    out
}

/// How many mistakes the checker alone finds, and those that the whole check
/// does not tell.
pub fn faults(src: &str, name: &str) -> (usize, Vec<String>) {
    let (t, r) = read(src, name);
    let all = newbf_comptime::check(&[(name.to_string(), src.to_string())]);
    let line = |lo: u32| t.src[..lo as usize].matches('\n').count() + 1;
    let own: Vec<_> = r.faults.iter().filter(|f| !f.memory).collect();
    let bad = own.iter().filter(|f| !all.iter().any(|m| m.line == line(f.lo) && m.message == f.message && m.warning == f.warning));
    (own.len(), bad.map(|f| format!("{name}:{}: {}", line(f.lo), f.message)).collect())
}
