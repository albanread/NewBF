//! N34: const generic *types* (`class A<T, C> where C : const int`), the
//! first source pre-pass: a file it changes is parsed again, and every other
//! pre-pass sees the result.
//!
//! As const generic methods (const_generic.rs), by copy: each `A<int, 3>`
//! whose const argument is a constant becomes `A__newbf_c3<int>`, a copy of
//! the type, declared after it, in which `C` is the literal. The argument may
//! be an integer expression of literals (inside another copy a parameter is
//! one: `A<T, const C + 100>`), `true`/`false`, a dotted path (an enum case
//! or a constant, `const EnumA.A`), a string literal, N35 a range (`-3...3`,
//! `2...`) or the name of a constant of an enclosing type, of any type
//! (`const cPair`; an integer constant counts as its number). References are found
//! on the tokens, so they are rewritten wherever a type can stand.
//!
//! `comptype(F(…))`, with `F` a static method of the same type whose body
//! only returns `typeof(X)`, is `X`.
//!
//! N43: the type's extensions are copied with it.
//!
//! Not done: a struct value written out (`const .(1, 2)`), `SpecializedGenericType` reflection (the
//! copy is a type of its own, and its name shows in `GetFullName`).

use crate::fxmap::{HashMap, HashSet};

use newbf_lexer::{FileId, Keyword, Token, TokenKind, lex};
use newbf_parser::{CompUnit, Expr, Item, Member, MethodBody, Modifier, PrefixKw, Stmt, TypeDecl, TypeKind, WhereClause};

type Edits = Vec<(usize, usize, String)>;

/// One generic type with const parameters.
struct CgType {
    file: usize,
    lo: usize,
    hi: usize,
    name: (usize, usize),
    /// The `<…>` list (`<` to `>` inclusive).
    glist: (usize, usize),
    gparams: Vec<String>,
    is_const: Vec<bool>,
    wheres: Vec<(usize, usize)>,
    within: Vec<(usize, usize)>,
}

/// `var x = new T(…);` and `let y = 5;` as fields: the `var` becomes the type
/// the initializer names (a literal's own, or that of its `new`).
pub(crate) fn var_field_edits(inputs: &[(&str, &CompUnit)]) -> Vec<Edits> {
    let mut out: Vec<Edits> = vec![Vec::new(); inputs.len()];
    for (fi, (src, unit)) in inputs.iter().enumerate() {
        each_type(&unit.items, &mut |td| {
            for m in &td.members {
                if let Member::Field { ty, init: Some(e), .. } = m
                    && matches!(ty.span().text(src), "var" | "let")
                    && let Some(t) = init_type(e, src)
                {
                    let sp = ty.span();
                    out[fi].push((sp.lo as usize, sp.hi as usize, t));
                }
            }
        });
        if src.contains("[?]") {
            sized_text_edits(src, &mut out[fi]);
        }
    }
    let mut statics = HashSet::default();
    for (src, unit) in inputs {
        generic_statics(&unit.items, src, &mut statics);
    }
    let names: HashSet<String> = statics.iter().map(|(_, m)| format!("= .{m}(")).collect();
    for (fi, (src, _)) in inputs.iter().enumerate() {
        if names.iter().any(|n| src.contains(n)) {
            dot_generic_edits(src, &statics, &mut out[fi]);
        }
    }
    out
}

/// N35: the initializers that give a `T[?]` its length but are not `.(…)`:
/// `char8[?] a = "Abcd"` and the name of a `const String` (its bytes),
/// `"Test".ToConstNativeW()` (its characters and a 0, as `c_wchar`s), and
/// `int[2](3, 4)`. Each becomes the `.(…)` of its elements.
fn sized_text_edits(src: &str, out: &mut Edits) {
    let toks: Vec<Token> = lex(src, FileId(0)).into_iter().filter(|t| !t.kind.is_trivia()).collect();
    let text = |t: &Token| t.span.text(src);
    let chars = |it: &mut dyn Iterator<Item = String>| format!(".({})", it.collect::<Vec<_>>().join(", "));
    for w in 1..toks.len() {
        let [lb, q, rb, name, eq, rest @ ..] = &toks[w..] else { break };
        if !(text(lb) == "[" && text(q) == "?" && text(rb) == "]" && name.kind == TokenKind::Ident && text(eq) == "=") {
            continue;
        }
        let Some(end) = rest.iter().position(|t| t.kind == TokenKind::Semicolon) else { continue };
        let init = &rest[..end];
        let Some(first) = init.first() else { continue };
        let words: Vec<&str> = init.iter().skip(1).map(text).collect();
        let span = (first.span.lo as usize, init[end - 1].span.hi as usize);
        if first.kind == TokenKind::Str && words == [".", "ToConstNativeW", "(", ")"] {
            let s = crate::lower::decode_string_literal(text(first));
            out.push((span.0, span.1, chars(&mut s.chars().chain(['\0']).map(|c| format!("'\\u{{{:x}}}'", c as u32)))));
        } else if text(&toks[w - 1]) == "char8" && words.is_empty() {
            let lit = match first.kind {
                TokenKind::Str => Some(first),
                TokenKind::Ident => toks.windows(5).find_map(|t| {
                    (text(&t[0]) == "const" && text(&t[1]) == "String" && text(&t[2]) == text(first) && t[4].kind == TokenKind::Str)
                        .then_some(&t[4])
                }),
                _ => None,
            };
            if let Some(l) = lit {
                let s = crate::lower::decode_string_literal(text(l));
                out.push((span.0, span.1, chars(&mut s.bytes().map(|b| format!("'\\x{b:02x}'")))));
            }
        } else if first.kind == TokenKind::Ident && words.len() > 3 && words[0] == "[" && words[2] == "]" && words[3] == "(" {
            out.push((span.0, init[3].span.hi as usize, ".".to_string()));
        }
    }
}

/// N35: `Pool<int> p = .Make(3)` where `Make` is a static generic method of
/// `Pool<T>` becomes `= Pool<int>.Make(3)`: its type arguments come from the
/// arguments, before anything knows what the dot stands for.
fn dot_generic_edits(src: &str, statics: &HashSet<(String, String)>, out: &mut Edits) {
    let toks: Vec<Token> = lex(src, FileId(0)).into_iter().filter(|t| !t.kind.is_trivia()).collect();
    let text = |i: usize| toks.get(i).map_or("", |t| t.span.text(src));
    for i in 2..toks.len() {
        if !(text(i) == "=" && text(i + 1) == "." && text(i + 3) == "(" && text(i - 2) == ">") {
            continue;
        }
        let mut depth = 0;
        let Some(open) = (0..i - 1).rev().take(64).find(|&j| {
            depth += match text(j) {
                ">" => 1,
                "<" => -1,
                _ => 0,
            };
            depth == 0
        }) else {
            continue;
        };
        if open > 0 && statics.contains(&(text(open - 1).to_string(), text(i + 2).to_string())) {
            let ty = &src[toks[open - 1].span.lo as usize..toks[i - 2].span.hi as usize];
            let at = toks[i + 1].span.lo as usize;
            out.push((at, at, ty.to_string()));
        }
    }
}

/// The (type, method) names of the generic types' static generic methods.
fn generic_statics(items: &[Item], src: &str, out: &mut HashSet<(String, String)>) {
    fn ty(td: &TypeDecl, src: &str, out: &mut HashSet<(String, String)>) {
        for m in &td.members {
            match m {
                Member::Nested(n) => ty(n, src, out),
                Member::Method { name, modifiers, generic_params, .. }
                    if !td.generic_params.is_empty()
                        && !generic_params.is_empty()
                        && modifiers.iter().any(|(m, _)| *m == Modifier::Static) =>
                {
                    out.insert((td.name.text(src).to_string(), name.text(src).to_string()));
                }
                _ => {}
            }
        }
    }
    for i in items {
        match i {
            Item::Namespace { body: Some(b), .. } => generic_statics(b, src, out),
            Item::Type(td) => ty(td, src, out),
            _ => {}
        }
    }
}

fn init_type(e: &Expr, src: &str) -> Option<String> {
    Some(match e {
        Expr::Paren { inner, .. } => return init_type(inner, src),
        Expr::Unary { operand, .. } if matches!(**operand, Expr::Int(_) | Expr::Float(_)) => {
            return init_type(operand, src);
        }
        Expr::Int(s) => {
            let t = s.text(src).to_ascii_uppercase();
            let t = if t.ends_with("UL") || t.ends_with("LU") {
                "uint64"
            } else if t.ends_with('L') {
                "int64"
            } else if t.ends_with('U') {
                "uint"
            } else {
                "int"
            };
            t.to_string()
        }
        Expr::Float(s) if s.text(src).ends_with(['f', 'F']) => "float".to_string(),
        Expr::Float(_) => "double".to_string(),
        Expr::Bool(_) => "bool".to_string(),
        Expr::Char(_) => "char8".to_string(),
        Expr::Str(_) => "String".to_string(),
        Expr::Prefix { kw: PrefixKw::New, operand, .. } => {
            let mut callee = &**operand;
            while let Expr::Call { callee: c, .. } | Expr::Initializer { base: c, .. } = callee {
                callee = c;
            }
            matches!(callee, Expr::Ident(_) | Expr::Generic { .. } | Expr::Member { .. })
                .then(|| callee.span().text(src).to_string())?
        }
        _ => return None,
    })
}

pub(crate) fn const_type_edits(inputs: &[(&str, &CompUnit)]) -> Vec<Edits> {
    let mut out: Vec<Edits> = vec![Vec::new(); inputs.len()];
    let has = |s: &str| s.contains(": const");
    if !inputs.iter().any(|(s, _)| has(s) || s.contains("comptype")) {
        return out;
    }
    let mut types: HashMap<String, Vec<CgType>> = HashMap::default();
    for (fi, (src, unit)) in inputs.iter().enumerate() {
        if src.contains("comptype") {
            comptype_edits(src, unit, &mut out[fi]);
        }
        if has(src) {
            each_type(&unit.items, &mut |td| index_type(td, src, fi, &mut types));
        }
    }
    if types.is_empty() {
        return out;
    }
    let mut exts: HashMap<String, Vec<CgType>> = HashMap::default();
    for (fi, (src, unit)) in inputs.iter().enumerate() {
        if src.contains("extension") && types.keys().any(|n| src.contains(n.as_str())) {
            each_type(&unit.items, &mut |td| index_extension(td, src, fi, &types, &mut exts));
        }
    }
    let mut want: Vec<Want> = Vec::new();
    for (fi, (src, unit)) in inputs.iter().enumerate() {
        if types.keys().any(|n| src.contains(n.as_str())) {
            let mut consts = Consts::default();
            const_names(&unit.items, src, "", &mut consts);
            local_consts(src, &mut consts);
            refs(src, &types, &consts, &mut out[fi], &mut want);
        }
    }
    let mut made: HashSet<(usize, usize, String)> = HashSet::default();
    // (N41: those an earlier round has made.)
    let mut there: HashSet<String> = HashSet::default();
    for (src, unit) in inputs.iter().filter(|(s, _)| s.contains("__newbf_c")) {
        each_type(&unit.items, &mut |td| {
            // (An extension may hold what the type writes at compile time.)
            if td.kind != TypeKind::Extension {
                there.insert(td.name.text(src).to_string());
            }
        });
    }
    while let Some(w) = want.pop() {
        let t = &types[&w.name][w.which];
        if there.contains(&w.new_name) {
            continue;
        }
        if made.len() > 1000 || !made.insert((t.file, t.lo, w.new_name.clone())) {
            continue;
        }
        let theirs = exts.get(&w.name).into_iter().flatten().filter(|e| e.is_const == t.is_const);
        for t in std::iter::once(t).chain(theirs) {
            let text = clone_text(t, inputs[t.file].0, &w, &out[t.file]);
            let mut inner = Vec::new();
            refs(&text, &types, &Consts::default(), &mut inner, &mut want);
            out[t.file].push((t.hi, t.hi, format!(" {}", apply(&text, inner))));
        }
    }
    out
}

pub(crate) fn each_type<'a>(items: &'a [Item], f: &mut dyn FnMut(&'a TypeDecl)) {
    fn nested<'a>(td: &'a TypeDecl, f: &mut dyn FnMut(&'a TypeDecl)) {
        f(td);
        for m in &td.members {
            if let Member::Nested(inner) = m {
                nested(inner, f);
            }
        }
    }
    for it in items {
        match it {
            Item::Namespace { body: Some(body), .. } => each_type(body, f),
            Item::Type(td) => nested(td, f),
            _ => {}
        }
    }
}

/// `where N : const int`.
pub(crate) fn is_const_where(w: &WhereClause, src: &str) -> bool {
    w.constraints.first().is_some_and(|first| {
        let between = src.get(w.name.hi as usize..first.span().lo as usize).unwrap_or("");
        between.split(|c: char| !c.is_alphanumeric()).any(|t| t == "const")
    })
}

/// N43: `extension A<T, C>` of one of `types`: its parameters are constants
/// where the type's are, whether it says so again or not.
fn index_extension(td: &TypeDecl, src: &str, fi: usize, types: &HashMap<String, Vec<CgType>>, out: &mut HashMap<String, Vec<CgType>>) {
    if td.generic_params.is_empty() || td.kind != TypeKind::Extension {
        return;
    }
    if let Some(of) = types.get(td.name.text(src)).and_then(|v| v.iter().find(|t| t.gparams.len() == td.generic_params.len())) {
        index_as(td, src, fi, of.is_const.clone(), out);
    }
}

fn index_type(td: &TypeDecl, src: &str, fi: usize, out: &mut HashMap<String, Vec<CgType>>) {
    if td.generic_params.is_empty() || td.kind == TypeKind::Extension {
        return;
    }
    index_as(td, src, fi, vec![false; td.generic_params.len()], out);
}

fn index_as(td: &TypeDecl, src: &str, fi: usize, mut is_const: Vec<bool>, out: &mut HashMap<String, Vec<CgType>>) {
    let gparams: Vec<String> = td.generic_params.iter().map(|g| g.name.text(src).to_string()).collect();
    let mut wheres = Vec::new();
    for w in &td.constraints {
        let Some(gi) = gparams.iter().position(|g| g == w.name.text(src)) else { continue };
        if !is_const_where(w, src) {
            continue;
        }
        is_const[gi] = true;
        let wlo = src[..w.span.lo as usize].rfind("where").filter(|&i| i >= td.span.lo as usize);
        wheres.push((wlo.unwrap_or(w.span.lo as usize), w.span.hi as usize));
    }
    if !is_const.contains(&true) {
        return;
    }
    let first = td.generic_params[0].span.lo as usize;
    let last = td.generic_params[gparams.len() - 1].span.hi as usize;
    let (Some(lt), Some(gt)) = (src[..first].rfind('<'), src[last..].find('>')) else { return };
    out.entry(td.name.text(src).to_string()).or_default().push(CgType {
        file: fi,
        lo: td.span.lo as usize,
        hi: td.span.hi as usize,
        name: (td.name.lo as usize, td.name.hi as usize),
        glist: (lt, last + gt + 1),
        gparams,
        is_const,
        wheres,
        within: td
            .members
            .iter()
            .filter_map(|m| match m {
                Member::Nested(n) if n.constraints.iter().any(|w| is_const_where(w, src)) => Some((n.span.lo as usize, n.span.hi as usize)),
                _ => None,
            })
            .collect(),
    });
}

/// N35: the constants of each type: its source range, then name and value
/// (an integer, or the qualified name).
#[derive(Default)]
struct Consts(Vec<(usize, usize, Vec<(String, String)>)>);

impl Consts {
    /// The value of a lone name, from the innermost type around it.
    fn value(&self, toks: &[Token], src: &str) -> Option<String> {
        let t = match toks {
            [k, t] if k.kind == TokenKind::Keyword(Keyword::Const) => t,
            [t] => t,
            _ => return None,
        };
        let (at, name) = (t.span.lo as usize, t.span.text(src));
        self.0
            .iter()
            .filter(|(lo, hi, _)| *lo <= at && at < *hi)
            .rev()
            .find_map(|(_, _, cs)| cs.iter().find(|(n, _)| n == name).map(|(_, v)| v.clone()))
    }
}

fn const_names(items: &[Item], src: &str, path: &str, out: &mut Consts) {
    fn of_type(td: &TypeDecl, src: &str, path: &str, out: &mut Consts) {
        let path = format!("{path}{}.", td.name.text(src));
        let mut names = Vec::new();
        if td.generic_params.is_empty() {
            for m in &td.members {
                let Member::Field { name, modifiers, init: Some(e), .. } = m else { continue };
                if modifiers.iter().any(|(x, _)| *x == Modifier::Const) {
                    let n = name.text(src);
                    let v = const_value_text(e.span().text(src)).filter(|v| v.parse::<i64>().is_ok());
                    names.push((n.to_string(), v.unwrap_or_else(|| format!("{path}{n}"))));
                }
            }
        }
        out.0.push((td.span.lo as usize, td.span.hi as usize, names));
        for m in &td.members {
            if let Member::Nested(inner) = m {
                of_type(inner, src, &path, out);
            }
        }
    }
    for it in items {
        match it {
            Item::Namespace { body: Some(body), .. } => const_names(body, src, path, out),
            Item::Type(td) => of_type(td, src, path, out),
            _ => {}
        }
    }
}

/// N43: the integer constants declared in a body, from there to the end of
/// the block.
fn local_consts(src: &str, out: &mut Consts) {
    if !src.contains("const ") {
        return;
    }
    let toks: Vec<Token> = lex(src, FileId(0)).into_iter().filter(|t| !t.kind.is_trivia()).collect();
    // The entries of each open block.
    let mut open: Vec<Vec<usize>> = Vec::new();
    for (i, t) in toks.iter().enumerate() {
        match t.kind {
            TokenKind::LBrace => open.push(Vec::new()),
            TokenKind::RBrace => {
                for k in open.pop().unwrap_or_default() {
                    out.0[k].1 = t.span.lo as usize;
                }
            }
            TokenKind::Keyword(Keyword::Const)
                if let Some([_, name, eq]) = toks.get(i + 1..i + 4)
                    && name.kind == TokenKind::Ident
                    && eq.kind == TokenKind::Assign
                    && let Some(len) = toks[i + 4..].iter().position(|t| t.kind == TokenKind::Semicolon)
                    && let Some(v) = const_value(&toks[i + 4..i + 4 + len], src)
                    && v.parse::<i64>().is_ok()
                    && let Some(here) = open.last_mut() =>
            {
                here.push(out.0.len());
                out.0.push((t.span.lo as usize, src.len(), vec![(name.span.text(src).to_string(), v)]));
            }
            _ => {}
        }
    }
}

/// A copy to make: of `types[name][which]`, with these const values.
struct Want {
    name: String,
    which: usize,
    values: Vec<String>,
    new_name: String,
}

/// The rewrites of every reference in `src` to a type in `types` whose const
/// arguments are constants.
fn refs(src: &str, types: &HashMap<String, Vec<CgType>>, consts: &Consts, edits: &mut Edits, want: &mut Vec<Want>) {
    let mut toks: Vec<Token> = Vec::new();
    crate::nested_lift::tokens_with_holes(src, 0, src.len(), &mut toks);
    let mut i = 0;
    while i + 1 < toks.len() {
        if toks[i].kind == TokenKind::Ident
            && toks[i + 1].kind == TokenKind::Lt
            && let Some(cands) = types.get(toks[i].span.text(src))
            && let Some((args, hi)) = generic_args(&toks, i + 1)
        {
            let name = toks[i].span.text(src);
            for (which, t) in cands.iter().enumerate() {
                if t.gparams.len() != args.len() {
                    continue;
                }
                let mut values = Vec::new();
                let mut rest = Vec::new();
                for (k, &(a, b)) in args.iter().enumerate() {
                    let ts = &toks[a..b];
                    if t.is_const[k] {
                        match const_value(ts, src).or_else(|| consts.value(ts, src)) {
                            Some(v) => values.push(v),
                            None => break,
                        }
                    } else if let (Some(f), Some(l)) = (ts.first(), ts.last()) {
                        // An argument may hold such a reference itself.
                        let text = &src[f.span.lo as usize..l.span.hi as usize];
                        // `A<B<3>>`: the inner `>` of a `>>` token.
                        let text = balance(text);
                        let mut inner = Vec::new();
                        refs(&text, types, consts, &mut inner, want);
                        rest.push(apply(&text, inner));
                    }
                }
                if values.len() + rest.len() != args.len() {
                    continue;
                }
                let suffix: Vec<String> = values.iter().map(|v| suffix_of(v)).collect();
                let new_name = format!("{name}__newbf_c{}", suffix.join("_"));
                let g = if rest.is_empty() { String::new() } else { format!("<{}>", rest.join(", ")) };
                edits.push((toks[i].span.lo as usize, hi, format!("{new_name}{g}")));
                want.push(Want { name: name.to_string(), which, values, new_name });
                while i < toks.len() && (toks[i].span.lo as usize) < hi {
                    i += 1;
                }
                i -= 1;
                break;
            }
        }
        i += 1;
    }
}

/// Drop the surplus `>` a split `>>` leaves at the end of an argument.
fn balance(text: &str) -> String {
    let (mut open, mut t) = (text.matches('<').count(), text.to_string());
    let mut close = text.matches('>').count() - text.matches("=>").count();
    while close > open && t.ends_with('>') {
        t.pop();
        close -= 1;
        open = t.matches('<').count();
    }
    t
}

/// The arguments of the `<…>` whose `<` is `toks[at]`, as token ranges, and
/// the source offset after its `>` (half of a `>>` is one).
pub(crate) fn generic_args(toks: &[Token], at: usize) -> Option<(Vec<(usize, usize)>, usize)> {
    let mut args = Vec::new();
    let (mut angle, mut paren) = (1i32, 0i32);
    let mut start = at + 1;
    for (i, t) in toks.iter().enumerate().skip(at + 1) {
        match t.kind {
            TokenKind::LParen | TokenKind::LBracket => paren += 1,
            TokenKind::RParen | TokenKind::RBracket => {
                paren -= 1;
                if paren < 0 {
                    return None;
                }
            }
            TokenKind::Lt => angle += 1,
            TokenKind::Gt if paren == 0 => {
                angle -= 1;
                if angle == 0 {
                    args.push((start, i));
                    return Some((args, t.span.hi as usize));
                }
            }
            TokenKind::Shr if paren == 0 => {
                if angle == 1 {
                    args.push((start, i));
                    return Some((args, t.span.lo as usize + 1));
                }
                angle -= 2;
                if angle == 0 {
                    args.push((start, i + 1));
                    return Some((args, t.span.hi as usize));
                }
            }
            TokenKind::Comma if angle == 1 && paren == 0 => {
                args.push((start, i));
                start = i + 1;
            }
            TokenKind::Semicolon | TokenKind::LBrace | TokenKind::RBrace | TokenKind::Eof => return None,
            _ => {}
        }
    }
    None
}

pub(crate) fn const_value_text(text: &str) -> Option<String> {
    let toks: Vec<Token> =
        lex(text, FileId(0)).into_iter().filter(|t| !t.kind.is_trivia() && t.kind != TokenKind::Eof).collect();
    const_value(&toks, text)
}

/// The constant the tokens of a const argument write, as source text.
fn const_value(toks: &[Token], src: &str) -> Option<String> {
    let toks = match toks.first()?.kind {
        TokenKind::Keyword(Keyword::Const) => &toks[1..],
        _ => toks,
    };
    let text = |t: &Token| t.span.text(src);
    match toks {
        [t] if t.kind == TokenKind::Str => return Some(text(t).to_string()),
        [t] if matches!(text(t), "true" | "false") => return Some(text(t).to_string()),
        [a, rest @ ..]
            if a.kind == TokenKind::Ident
                && !rest.is_empty()
                && rest.len() % 2 == 0
                && rest.chunks(2).all(|c| c[0].kind == TokenKind::Dot && c[1].kind == TokenKind::Ident) =>
        {
            return Some(toks.iter().map(text).collect());
        }
        _ => {}
    }
    // N35: a range of integers, open at either end.
    let (mut depth, mut cut) = (0, None);
    for (i, t) in toks.iter().enumerate() {
        match t.kind {
            TokenKind::LParen => depth += 1,
            TokenKind::RParen => depth -= 1,
            _ if depth == 0 && matches!(text(t), "..." | "..<") => cut = Some(i),
            _ => {}
        }
    }
    if let Some(i) = cut {
        let side = |ts: &[Token]| -> Option<String> {
            if ts.is_empty() { Some(String::new()) } else { const_value(ts, src).filter(|v| v.parse::<i64>().is_ok()) }
        };
        return Some(format!("{}{}{}", side(&toks[..i])?, text(&toks[i]), side(&toks[i + 1..])?));
    }
    let words: Vec<&str> = toks.iter().map(text).collect();
    let mut at = 0;
    let v = shift(&words, &mut at)?;
    (at == words.len()).then(|| v.to_string())
}

/// N44: `1 << 4`, `16 >> 2`, whose sides are sums.
fn shift(w: &[&str], at: &mut usize) -> Option<i64> {
    let mut v = sum(w, at)?;
    while let Some(op @ (&"<<" | &">>")) = w.get(*at) {
        *at += 1;
        let r = u32::try_from(sum(w, at)?).ok().filter(|r| *r < 63)?;
        v = if *op == ">>" { v >> r } else { v.checked_mul(1 << r)? };
    }
    Some(v)
}

fn sum(w: &[&str], at: &mut usize) -> Option<i64> {
    let mut v = product(w, at)?;
    while let Some(op @ (&"+" | &"-")) = w.get(*at) {
        *at += 1;
        let r = product(w, at)?;
        v = if *op == "+" { v.checked_add(r)? } else { v.checked_sub(r)? };
    }
    Some(v)
}

fn product(w: &[&str], at: &mut usize) -> Option<i64> {
    let mut v = unary(w, at)?;
    while let Some(op @ (&"*" | &"/" | &"%")) = w.get(*at) {
        *at += 1;
        let r = unary(w, at)?;
        v = match *op {
            "*" => v.checked_mul(r)?,
            "/" => v.checked_div(r)?,
            _ => v.checked_rem(r)?,
        };
    }
    Some(v)
}

fn unary(w: &[&str], at: &mut usize) -> Option<i64> {
    let t = *w.get(*at)?;
    *at += 1;
    match t {
        "-" => unary(w, at)?.checked_neg(),
        "+" => unary(w, at),
        "(" => {
            let v = shift(w, at)?;
            (*w.get(*at)? == ")").then(|| *at += 1)?;
            Some(v)
        }
        _ => {
            let t = t.replace(['_', '\''], "");
            match t.strip_prefix("0x") {
                Some(h) => i64::from_str_radix(h, 16).ok(),
                None => t.parse().ok(),
            }
        }
    }
}

/// A value as part of a type name.
pub(crate) fn suffix_of(v: &str) -> String {
    if v.starts_with(['"', '@']) {
        // FNV-1a: the same text names the same copy on every host.
        let h = v.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
        return format!("s{h:016x}");
    }
    v.replace('-', "m").replace("...", "_to_").replace("..<", "_below_").replace('.', "_")
}

/// The text a const parameter is replaced by in a copy.
fn bound_text(v: &str) -> String {
    if v.starts_with('-') || v.contains("..") && !v.starts_with(['"', '@']) { format!("({v})") } else { v.to_string() }
}

/// The type's text with its const parameters bound, renamed, on one line
/// (but for the lines of a multi-line string literal).
fn clone_text(t: &CgType, src: &str, w: &Want, done: &Edits) -> String {
    let mut binds: HashMap<&str, String> = HashMap::default();
    let mut kept = Vec::new();
    let mut values = w.values.iter();
    for (g, c) in t.gparams.iter().zip(&t.is_const) {
        if *c {
            let v = values.next().expect("a value per const parameter");
            binds.insert(g, bound_text(v));
        } else {
            kept.push(g.as_str());
        }
    }
    let mut edits: Edits = vec![(t.name.0, t.name.1, w.new_name.clone())];
    edits.push((t.glist.0, t.glist.1, if kept.is_empty() { String::new() } else { format!("<{}>", kept.join(", ")) }));
    edits.extend(t.wheres.iter().map(|&(lo, hi)| (lo, hi, String::new())));
    // N43: a type nested in it with constants of its own is copied by itself.
    edits.extend(t.within.iter().map(|&(lo, hi)| (lo, hi, String::new())));
    // `comptype` folds inside the type.
    edits.extend(done.iter().filter(|(lo, hi, _)| lo < hi && *lo >= t.lo && *hi <= t.hi && src[*lo..].starts_with("comptype")).cloned());
    let body = &src[t.lo..t.hi];
    let mut prev = TokenKind::Eof;
    for tk in lex(body, FileId(0)) {
        let (lo, hi) = (t.lo + tk.span.lo as usize, t.lo + tk.span.hi as usize);
        let before = prev;
        if !tk.kind.is_trivia() {
            prev = tk.kind;
        }
        if edits.iter().any(|&(a, b, _)| lo >= a && hi <= b && a < b) {
            continue;
        }
        if tk.kind == TokenKind::LineComment {
            edits.push((lo, hi, String::new()));
        } else if tk.kind.is_trivia() && src[lo..hi].contains('\n') {
            edits.push((lo, hi, " ".to_string()));
        } else if tk.kind == TokenKind::InterpStr {
            // A hole that names a parameter: `{C}`, N42 `{C * 2}`.
            let mut inner: Vec<Token> = Vec::new();
            crate::nested_lift::tokens_with_holes(src, lo, hi, &mut inner);
            let mut at = TokenKind::Eof;
            let mut holes: Edits = Vec::new();
            for t in inner {
                let (a, z) = (t.span.lo as usize, t.span.hi as usize);
                if t.kind == TokenKind::Ident
                    && !matches!(at, TokenKind::Dot | TokenKind::QuestionDot)
                    && let Some(v) = binds.get(&src[a..z])
                {
                    holes.push((a - lo, z - lo, v.clone()));
                }
                at = t.kind;
            }
            holes.dedup();
            edits.push((lo, hi, apply(&src[lo..hi], holes)));
        } else if tk.kind == TokenKind::Ident
            && !matches!(before, TokenKind::Dot | TokenKind::QuestionDot)
            && let Some(v) = binds.get(&src[lo..hi])
        {
            edits.push((lo, hi, v.clone()));
        }
    }
    let edits = edits.into_iter().map(|(a, b, x)| (a - t.lo, b - t.lo, x)).collect();
    apply(body, edits)
}

pub(crate) fn apply(src: &str, mut edits: Edits) -> String {
    edits.sort_by_key(|e| (e.0, e.1));
    let mut text = String::with_capacity(src.len());
    let mut cur = 0;
    for (lo, hi, t) in edits {
        if lo < cur {
            continue;
        }
        text.push_str(&src[cur..lo]);
        text.push_str(&t);
        cur = hi;
    }
    text.push_str(&src[cur..]);
    text
}

/// `comptype(F(…))` folds (see the module docs).
fn comptype_edits(src: &str, unit: &CompUnit, out: &mut Edits) {
    let toks: Vec<Token> = lex(src, FileId(0)).into_iter().filter(|t| !t.kind.is_trivia()).collect();
    each_type(&unit.items, &mut |td| {
        for w in 0..toks.len() {
            let t = &toks[w];
            if t.kind != TokenKind::Keyword(Keyword::Comptype) || t.span.lo < td.span.lo || t.span.hi > td.span.hi {
                continue;
            }
            let [_, open, f, call, ..] = &toks[w..] else { continue };
            if open.kind != TokenKind::LParen || f.kind != TokenKind::Ident {
                continue;
            }
            // N35: `comptype(F<T, T2>())`: the arguments go into `X`.
            let mut targs: Vec<String> = Vec::new();
            let after = if call.kind == TokenKind::Lt {
                let Some((args, hi)) = generic_args(&toks, w + 3) else { continue };
                targs.extend(args.iter().map(|&(a, b)| {
                    src[toks[a].span.lo as usize..toks[b - 1].span.hi as usize].to_string()
                }));
                toks.iter().find(|t| t.span.lo as usize >= hi).map(|t| t.kind)
            } else {
                Some(call.kind)
            };
            if after != Some(TokenKind::LParen) {
                continue;
            }
            let mut depth = 0;
            let Some(close) = toks[w + 1..].iter().find(|t| {
                match t.kind {
                    TokenKind::LParen => depth += 1,
                    TokenKind::RParen => depth -= 1,
                    _ => {}
                }
                depth == 0
            }) else {
                continue;
            };
            let Some(ty) = td.members.iter().find_map(|m| match m {
                Member::Method { name, generic_params, body, .. }
                    if name.text(src) == f.span.text(src) && generic_params.len() == targs.len() =>
                {
                    let ty = returned_type(body, src)?;
                    let mut edits = Edits::new();
                    for t in lex(&ty, FileId(0)) {
                        if let Some(k) = generic_params.iter().position(|g| g.name.text(src) == t.span.text(&ty)) {
                            edits.push((t.span.lo as usize, t.span.hi as usize, targs[k].clone()));
                        }
                    }
                    Some(apply(&ty, edits))
                }
                _ => None,
            }) else {
                continue;
            };
            let (lo, hi) = (t.span.lo as usize, close.span.hi as usize);
            if !out.iter().any(|e| e.0 == lo) {
                let nl = "\n".repeat(src[lo..hi].matches('\n').count());
                out.push((lo, hi, ty + &nl));
            }
        }
    });
}

/// `X` of a body that is only `return typeof(X);` or `=> typeof(X)`.
fn returned_type(body: &MethodBody, src: &str) -> Option<String> {
    let e = match body {
        MethodBody::Expr(e) => e,
        MethodBody::Block(Stmt::Block { stmts, .. }) => match stmts.as_slice() {
            [Stmt::Return { value: Some(e), .. }] => e,
            _ => return None,
        },
        _ => return None,
    };
    let t = e.span().text(src);
    let inner = t.strip_prefix("typeof")?.trim().strip_prefix('(')?.strip_suffix(')')?;
    Some(inner.trim().to_string())
}
