//! N36: the non-generic types nested in a generic one that use its type
//! parameters (`class Outer<T> { struct Cursor { T mVal; } }`), in the source
//! pre-pass: each becomes a generic type of its own, `Cursor<T>`, so that
//! `Outer<int>.Cursor` is `Cursor<int>` wherever a type can stand, also as a
//! type argument. (It used to be an untyped pointer.)
//!
//! Found on the tokens: `Outer<args>.Cursor` anywhere, and a bare `Cursor`
//! inside `Outer` (with its own parameters) and inside a type that derives
//! from `Outer<args>` (with those). A nested type that names no parameter of
//! the generic type is left alone: it is one type.
//!
//! N44: and the generic ones (`class Inner<U>`), as `Inner<T, U>`: the
//! outer type's parameters come first. Lifting is done twice, so that one in
//! one of those has all three; [`DONE`] says which have been lifted.
//!
//! **Decided:** generic types are found by simple name and number of
//! parameters, so a lifted type whose name and number another one has is
//! called `Outer__Cursor`.

use crate::fxmap::{HashMap, HashSet};

use newbf_lexer::{FileId, Span, Token, TokenKind, lex};
use newbf_parser::{CompUnit, Item, Member, Type, TypeDecl, TypeKind};

use crate::check::NOTE;
use crate::const_type::{each_type, generic_args, is_const_where};

type Edits = Vec<(usize, usize, String)>;

/// Behind the `<` of a generic type that has its outer type's parameters.
const DONE: &str = "/*with its outer type's*/";

thread_local! {
    /// What a lifted type is called, its own name, and how many of its
    /// parameters are the outer type's.
    static LIFTED: std::cell::RefCell<HashMap<String, (String, usize)>> = std::cell::RefCell::default();
}

/// `Outer.Inner` with `args`, as it was written: `Outer<int>.Inner<float>`.
pub(crate) fn shown(name: &str, args: &[String]) -> Option<String> {
    let (outer, last) = name.rsplit_once('.')?;
    let (inner, n) = LIFTED.with(|l| l.borrow().get(last).cloned())?;
    let (of, own) = args.split_at_checked(n)?;
    let list = |a: &[String]| if a.is_empty() { String::new() } else { format!("<{}>", a.join(", ")) };
    let outer = shown(outer, of).unwrap_or_else(|| format!("{outer}{}", list(of)));
    Some(format!("{outer}.{inner}{}", list(own)))
}

pub(crate) fn forget() {
    LIFTED.with(|l| l.borrow_mut().clear());
}

struct Lift {
    outer: String,
    arity: usize,
    inner: String,
    /// How many parameters it has of its own.
    own: usize,
    /// The name the generic type gets.
    name: String,
}

pub(crate) fn lift_edits(inputs: &[(&str, &CompUnit)]) -> Vec<Edits> {
    let mut out: Vec<Edits> = vec![Vec::new(); inputs.len()];
    let mut lifts: Vec<Lift> = Vec::new();
    for (fi, (src, unit)) in inputs.iter().enumerate() {
        if src.contains("SelfOuter") {
            each_type(&unit.items, &mut |td| self_outer(td, src, &mut out[fi]));
        }
    }
    for (src, unit) in inputs {
        let mut delegates = Vec::new();
        delegates_of(&unit.items, &mut delegates);
        // (Those that are lifted now: what is in them has its turn after.)
        let mut now: HashSet<u32> = HashSet::default();
        each_type(&unit.items, &mut |td| {
            if !now.contains(&td.name.lo) {
                find(td, src, &delegates, &mut lifts, &mut now);
            }
        });
    }
    if lifts.is_empty() {
        return out;
    }
    // Names taken by another generic type with as many parameters.
    let mut taken: HashMap<(String, usize), usize> = HashMap::default();
    for (src, unit) in inputs {
        each_type(&unit.items, &mut |td| {
            if !td.generic_params.is_empty() && td.kind != TypeKind::Extension {
                *taken.entry((td.name.text(src).to_string(), td.generic_params.len())).or_default() += 1;
            }
        });
    }
    for l in &lifts {
        *taken.entry((l.inner.clone(), l.arity + l.own)).or_default() += 1;
    }
    for l in &mut lifts {
        if taken[&(l.inner.clone(), l.arity + l.own)] > 1 {
            l.name = format!("{}__{}", l.outer, l.inner);
        }
    }
    LIFTED.with(|m| m.borrow_mut().extend(lifts.iter().map(|l| (l.name.clone(), (l.inner.clone(), l.arity)))));
    for (fi, (src, unit)) in inputs.iter().enumerate() {
        if lifts.iter().any(|l| src.contains(&l.outer)) {
            file_edits(src, unit, &lifts, &mut out[fi]);
        }
    }
    out
}

/// The name and the whole of each delegate declared in `items`.
fn delegates_of(items: &[Item], out: &mut Vec<(Span, Span)>) {
    for i in items {
        match i {
            Item::Delegate { name, span, .. } => out.push((*name, *span)),
            Item::Namespace { body: Some(b), .. } => delegates_of(b, out),
            _ => {}
        }
    }
}

/// The nested types of `td` to lift: those that name a parameter of `td`, or
/// another type that is lifted.
fn find(td: &TypeDecl, src: &str, delegates: &[(Span, Span)], lifts: &mut Vec<Lift>, now: &mut HashSet<u32>) {
    // (N47: one nested in an extension is as good.)
    if td.generic_params.is_empty() {
        return;
    }
    let nested: Vec<(&TypeDecl, HashSet<&str>)> = td
        .members
        .iter()
        .filter_map(|m| match m {
            Member::Nested(n) if n.kind != TypeKind::Extension && !src[n.name.hi as usize..].starts_with(&format!("<{DONE}")) => Some((n, words(n.span.text(src)))),
            _ => None,
        })
        .collect();
    let mut on: HashSet<&str> = td.generic_params.iter().map(|g| g.name.text(src)).collect();
    // (N40: `typealias Less = delegate bool(T a, T b);` names them as well.)
    for m in &td.members {
        if let Member::TypeAlias { name, target, .. } = m
            && words(target.span().text(src)).iter().any(|w| on.contains(w))
        {
            on.insert(name.text(src));
        }
    }
    // (N41: and so does a delegate declared in it, which the parser has lifted.)
    for (name, span) in delegates {
        if td.span.lo <= span.lo && span.hi <= td.span.hi && words(span.text(src)).iter().any(|w| on.contains(w)) {
            on.insert(name.text(src));
        }
    }
    let mut hit = vec![false; nested.len()];
    loop {
        let before = on.len();
        for (i, (n, ws)) in nested.iter().enumerate() {
            // A plain enum has no field of a parameter's type to keep.
            let lift = if n.kind == TypeKind::Enum && n.generic_params.is_empty() {
                ws.iter().any(|w| on.contains(w) || *w == "SelfOuter") && n.span.text(src).contains('(')
            } else {
                // N42: (every other: its statics are the instance's own)
                true
            };
            if !hit[i] && lift {
                hit[i] = true;
                on.insert(n.name.text(src));
            }
        }
        if on.len() == before {
            break;
        }
    }
    for ((n, _), _) in nested.iter().zip(&hit).filter(|(_, h)| **h) {
        let inner = n.name.text(src).to_string();
        now.insert(n.name.lo);
        lifts.push(Lift {
            outer: td.name.text(src).rsplit('.').next().unwrap_or_default().to_string(),
            arity: td.generic_params.len(),
            name: inner.clone(),
            inner,
            own: n.generic_params.len(),
        });
    }
}

/// N40: `SelfOuter` in a type nested in `td` is `td`, with its parameters.
fn self_outer(td: &TypeDecl, src: &str, out: &mut Edits) {
    // (An extension may name them anew, and is the type it extends.)
    let args: Vec<&str> = td.generic_params.iter().map(|g| g.name.text(src)).collect();
    let name = td.name.text(src);
    let name = if args.is_empty() { name.to_string() } else { format!("{name}<{}>", args.join(", ")) };
    for m in &td.members {
        let Member::Nested(n) = m else { continue };
        let within: Vec<(u32, u32)> = n.members.iter().filter_map(|m| if let Member::Nested(i) = m { Some((i.span.lo, i.span.hi)) } else { None }).collect();
        for t in lex(n.span.text(src), FileId(0)) {
            let (lo, hi) = (n.span.lo + t.span.lo, n.span.lo + t.span.hi);
            if t.kind == TokenKind::Ident
                && t.span.text(n.span.text(src)) == "SelfOuter"
                && !within.iter().any(|w| w.0 <= lo && hi <= w.1)
            {
                out.push((lo as usize, hi as usize, name.clone()));
            }
        }
    }
}

fn words(text: &str) -> HashSet<&str> {
    lex(text, FileId(0)).iter().filter(|t| t.kind == TokenKind::Ident).map(|t| t.span.text(text)).collect()
}

/// The tokens of `src[lo..hi]`, and behind an interpolated string those of its
/// `{…}`, and those of a type that the check has noted (N42).
pub(crate) fn tokens_with_holes(src: &str, lo: usize, hi: usize, out: &mut Vec<Token>) {
    let mut depth = 0i32;
    for mut t in lex(&src[lo..hi], FileId(0)) {
        if t.kind.is_trivia() {
            let (a, z) = (t.span.lo as usize + lo, t.span.hi as usize + lo);
            if src[a..z].starts_with(&NOTE[1..]) && z - a > 5 {
                let end = out.len();
                tokens_with_holes(src, a + NOTE.len() - 1, z - 2, out);
                while out.len() > end && out.last().is_some_and(|t| t.kind == TokenKind::Eof) {
                    out.pop();
                }
            }
            continue;
        }
        // (Within a hole, up to the `}` that ends it.)
        match t.kind {
            TokenKind::LBrace => depth += 1,
            TokenKind::RBrace => depth -= 1,
            _ => {}
        }
        t.span = Span { lo: t.span.lo + lo as u32, hi: t.span.hi + lo as u32, ..t.span };
        if lo > 0 && (depth < 0 || t.kind == TokenKind::Eof) {
            return;
        }
        out.push(t);
        if t.kind != TokenKind::InterpStr {
            continue;
        }
        let text = t.span.text(src).as_bytes();
        let (mut k, mut end) = (0, 0);
        while k < text.len() {
            if text[k] == b'{' && text.get(k + 1) == Some(&b'{') {
                k += 2;
                continue;
            }
            if text[k] == b'{' && k >= end {
                let from = out.len();
                tokens_with_holes(src, t.span.lo as usize + k + 1, t.span.hi as usize, out);
                end = out.get(from..).and_then(|l| l.last()).map_or(k, |l| l.span.hi as usize - t.span.lo as usize);
                // (What follows is not read together with the hole.)
                out.push(t);
            }
            k += 1;
        }
    }
}

/// The constraints of `td` that make a parameter a constant.
fn const_wheres(td: &TypeDecl, src: &str) -> String {
    let mut out = String::new();
    for w in td.constraints.iter().filter(|w| is_const_where(w, src)) {
        out += &format!("where {} : const {} ", w.name.text(src), w.constraints[0].span().text(src));
    }
    out
}

fn file_edits(src: &str, unit: &CompUnit, lifts: &[Lift], out: &mut Edits) {
    let mut toks: Vec<Token> = Vec::new();
    tokens_with_holes(src, 0, src.len(), &mut toks);
    let text = |i: usize| toks.get(i).map_or("", |t| t.span.text(src));
    // Where a bare inner name is short for one of which arguments: (from, to,
    // outer, arity, arguments, at the declaration).
    let mut scopes: Vec<(usize, usize, String, usize, String)> = Vec::new();
    let mut decls: HashSet<usize> = HashSet::default();
    each_type(&unit.items, &mut |td| {
        let name = td.name.text(src);
        let name = name.split('.').next_back().unwrap_or(name);
        let (lo, hi) = (td.span.lo as usize, td.span.hi as usize);
        if lifts.iter().any(|l| l.outer == name && l.arity == td.generic_params.len()) {
            let args: Vec<&str> = td.generic_params.iter().map(|g| g.name.text(src)).collect();
            scopes.push((lo, hi, name.to_string(), args.len(), args.join(", ")));
            for m in &td.members {
                if let Member::Nested(n) = m {
                    decls.insert(n.name.lo as usize);
                    // N43: a constant is one in the type of its own as well.
                    if lifts.iter().any(|l| l.outer == name && l.arity == args.len() && l.inner == n.name.text(src) && l.own == n.generic_params.len())
                        && let consts = const_wheres(td, src)
                        && !consts.is_empty()
                        && let Some(open) = toks.iter().find(|t| t.span.lo > n.name.hi && t.kind == TokenKind::LBrace)
                    {
                        out.push((open.span.lo as usize, open.span.lo as usize, consts));
                    }
                }
            }
        }
        for b in &td.bases {
            if let Type::Path { segments, .. } = b
                && let Some(s) = segments.last()
                && let (Some(a), Some(z)) = (s.args.first(), s.args.last())
                && lifts.iter().any(|l| l.outer == s.name.text(src) && l.arity == s.args.len())
            {
                let args = src[a.span().lo as usize..z.span().hi as usize].to_string();
                scopes.push((lo, hi, s.name.text(src).to_string(), s.args.len(), args));
            }
        }
    });
    for i in 0..toks.len() {
        if toks[i].kind != TokenKind::Ident {
            continue;
        }
        let (lo, hi) = (toks[i].span.lo as usize, toks[i].span.hi as usize);
        let word = text(i);
        // `Outer<args>.Cursor`.
        if toks[i + 1].kind == TokenKind::Lt
            && lifts.iter().any(|l| l.outer == word)
            && let Some((args, end)) = generic_args(&toks, i + 1)
            && let Some(d) = toks.iter().position(|t| t.span.lo as usize >= end)
            && toks[d].kind == TokenKind::Dot
            && let own = own_args(&toks, d + 2)
            && let Some(l) = lifts.iter().find(|l| l.outer == word && l.arity == args.len() && l.inner == text(d + 1) && l.own == own)
        {
            out.push((lo, hi, l.name.clone()));
            if own > 0 {
                out.push((end - 1, toks[d + 2].span.hi as usize, ", ".into()));
            } else {
                out.push((end, toks[d + 1].span.hi as usize, String::new()));
            }
            continue;
        }
        let own = own_args(&toks, i + 1);
        // A bare `Cursor`, or `Outer.Cursor` inside `Outer`.
        let dotted = i > 0 && matches!(toks[i - 1].kind, TokenKind::Dot | TokenKind::QuestionDot | TokenKind::DotDot);
        let Some((scope, l)) = scopes.iter().rev().filter(|s| s.0 <= lo && hi <= s.1).find_map(|s| {
            let l = lifts.iter().find(|l| l.outer == s.2 && l.arity == s.3 && l.inner == word && l.own == own)?;
            Some((s, l))
        }) else {
            continue;
        };
        if decls.contains(&lo) {
            out.push((lo, hi, l.name.clone()));
            match own {
                0 => out.push((hi, hi, format!("<{DONE}{}>", scope.4))),
                _ => out.push((hi, toks[i + 1].span.hi as usize, format!("<{DONE}{}, ", scope.4))),
            }
            continue;
        }
        // The name of a member or a variable (`Cursor Cursor;`).
        let named = i > 0
            && (toks[i - 1].kind == TokenKind::Ident || matches!(toks[i - 1].kind, TokenKind::Gt | TokenKind::Star))
            && matches!(text(i + 1), ";" | "=" | "{" | "," | ")" | "=>")
            && !matches!(text(i - 1), "is" | "as" | "case" | "in");
        if named {
            continue;
        }
        if dotted {
            if i > 1 && text(i - 2) == l.outer {
                out.push((toks[i - 2].span.lo as usize, lo, String::new()));
            } else {
                continue;
            }
        }
        match own {
            0 => out.push((lo, hi, format!("{}<{}>", l.name, scope.4))),
            _ => {
                out.push((lo, hi, l.name.clone()));
                out.push((hi, toks[i + 1].span.hi as usize, format!("<{}, ", scope.4)));
            }
        }
    }
}

/// How many type arguments (or parameters) are written at `toks[at]`.
fn own_args(toks: &[Token], at: usize) -> usize {
    match toks.get(at).map(|t| t.kind) {
        Some(TokenKind::Lt) => generic_args(toks, at).map_or(0, |a| a.0.len()),
        _ => 0,
    }
}
