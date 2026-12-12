//! N37: `using (var r = f()) { … }` in the source pre-pass: a block that
//! declares the resource, defers its `Dispose()` and runs the body, as
//! upstream's scope does (`{ var r = f(); defer r.Dispose(); { … } }`), so
//! `Dispose` runs on every way out and before the resource's own end. The
//! parser keeps the body only: the resource was never made nor disposed of.

use newbf_lexer::{FileId, Keyword, Token, TokenKind};
use newbf_parser::CompUnit;

pub(crate) fn using_edits(inputs: &[(&str, &CompUnit)]) -> Vec<Vec<(usize, usize, String)>> {
    inputs
        .iter()
        .map(|(src, _)| {
            let mut out = Vec::new();
            if !src.contains("using (") && !src.contains("using(") {
                return out;
            }
            let toks: Vec<Token> = newbf_lexer::lex(src, FileId(0)).into_iter().filter(|t| !t.kind.is_trivia()).collect();
            for i in 0..toks.len() {
                if toks[i].kind == TokenKind::Keyword(Keyword::Using)
                    && kind(&toks, i + 1) == Some(TokenKind::LParen)
                {
                    one(&toks, i, src, &mut out);
                }
            }
            out
        })
        .collect()
}

fn kind(t: &[Token], i: usize) -> Option<TokenKind> {
    t.get(i).map(|t| t.kind)
}

fn one(t: &[Token], i: usize, src: &str, out: &mut Vec<(usize, usize, String)>) {
    let Some(close) = group_end(t, i + 1) else { return };
    let Some(end) = stmt_end(t, close + 1) else { return };
    if close == i + 2 {
        return;
    }
    let (from, to) = (t[i + 2].span.lo as usize, t[close - 1].span.hi as usize);
    let mut depth = 0;
    let eq = (i + 2..close).find(|&k| {
        match t[k].kind {
            TokenKind::LParen | TokenKind::LBracket | TokenKind::LBrace => depth += 1,
            TokenKind::RParen | TokenKind::RBracket | TokenKind::RBrace => depth -= 1,
            _ => {}
        }
        depth == 0 && t[k].kind == TokenKind::Assign
    });
    let (head, name) = match eq {
        Some(k) if k > i + 3 && t[k - 1].kind == TokenKind::Ident => ("{ ".to_string(), t[k - 1].span.text(src).to_string()),
        _ => {
            let n = format!("__using{from}");
            (format!("{{ var {n} = "), n)
        }
    };
    out.push((t[i].span.lo as usize, from, head));
    out.push((to, t[close].span.hi as usize, format!("; defer {name}.Dispose();")));
    let at = t[end].span.hi as usize;
    out.push((at, at, " }".to_string()));
}

/// The token that closes the group `t[i]` opens.
fn group_end(t: &[Token], i: usize) -> Option<usize> {
    let mut depth = 0;
    for (k, tok) in t.iter().enumerate().skip(i) {
        match tok.kind {
            TokenKind::LParen | TokenKind::LBracket | TokenKind::LBrace => depth += 1,
            TokenKind::RParen | TokenKind::RBracket | TokenKind::RBrace => {
                depth -= 1;
                if depth == 0 {
                    return Some(k);
                }
            }
            _ => {}
        }
    }
    None
}

/// The last token of the statement that begins at `t[i]`.
fn stmt_end(t: &[Token], i: usize) -> Option<usize> {
    match kind(t, i)? {
        TokenKind::LBrace => group_end(t, i),
        TokenKind::Keyword(Keyword::If | Keyword::Using | Keyword::For | Keyword::While | Keyword::Switch) => {
            let end = stmt_end(t, group_end(t, i + 1)? + 1)?;
            match kind(t, end + 1) {
                Some(TokenKind::Keyword(Keyword::Else)) if kind(t, i) == Some(TokenKind::Keyword(Keyword::If)) => {
                    stmt_end(t, end + 2)
                }
                _ => Some(end),
            }
        }
        _ => {
            let mut k = i;
            loop {
                match kind(t, k)? {
                    TokenKind::LParen | TokenKind::LBracket | TokenKind::LBrace => k = group_end(t, k)?,
                    TokenKind::Semicolon => return Some(k),
                    _ => {}
                }
                k += 1;
            }
        }
    }
}
