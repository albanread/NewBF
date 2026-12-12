//! N34: `Compiler.Mixin("text")`, in the generator pre-pass. The call is
//! replaced by the statements in its text, which see and declare the
//! method's locals as if written there (upstream compiles the text at the
//! call). `Compiler.MixinRoot("text")` in a static `[Comptime]` method puts
//! its text into the code that calls the method: before the statement the
//! call is in, as upstream emits it when the call is evaluated.
//!
//! **Decided:** the text must be a string literal, or `scope String(…)` of
//! one, and must parse as statements. Text computed at compile time (from a
//! generic argument, `Compiler.Mixin(GetMathString<T, T2>(expr))`) would need
//! the comptime evaluator to run while a method body is lowered; such a call
//! is left as it is and stays an error. So does a `MixinRoot` whose method is
//! called where a statement cannot be put before the call (a loop's
//! condition, a lambda, another `[Comptime]` method).

use std::collections::HashMap;

use newbf_lexer::FileId;
use newbf_parser::{Attribute, CompUnit, Expr, Member, MethodBody, Modifier, Stmt, Type as AstType, TypeDecl};

use crate::const_type::each_type;
use crate::lower::{decode_string_literal, for_each_stmt_expr, walk_exprs};

type Edits = Vec<(usize, usize, String)>;

pub(crate) fn mixin_edits(inputs: &[(&str, &CompUnit)]) -> Vec<Edits> {
    let mut out: Vec<Edits> = vec![Vec::new(); inputs.len()];
    if !inputs.iter().any(|(s, _)| s.contains("Compiler.Mixin")) {
        return out;
    }
    // `(type, method)` to its root texts and the edits that take them out.
    let mut roots: HashMap<(String, String), (usize, Vec<String>, Edits)> = HashMap::new();
    for (fi, (src, unit)) in inputs.iter().enumerate() {
        if src.contains("Compiler.Mixin") {
            each_type(&unit.items, &mut |td| type_edits(td, src, fi, &mut out[fi], &mut roots));
        }
    }
    if roots.is_empty() {
        return out;
    }
    // Every call of a root method, and those a statement can go before.
    let mut calls: HashMap<(String, String), usize> = HashMap::new();
    let mut placed: HashMap<(String, String), Vec<(usize, usize)>> = HashMap::new();
    for (fi, (src, unit)) in inputs.iter().enumerate() {
        if !roots.keys().any(|(_, m)| src.contains(m.as_str())) {
            continue;
        }
        each_type(&unit.items, &mut |td| {
            let owner = td.name.text(src);
            let call_of = |e: &Expr| -> Option<(String, String)> {
                let Expr::Call { callee, .. } = e else { return None };
                let key = match &**callee {
                    Expr::Ident(n) => (owner.to_string(), n.text(src).to_string()),
                    Expr::Member { base, name, .. } => {
                        let b = base.span().text(src);
                        (b.rsplit('.').next().unwrap_or(b).trim().to_string(), name.text(src).to_string())
                    }
                    _ => return None,
                };
                roots.contains_key(&key).then_some(key)
            };
            for m in &td.members {
                let (attrs, body) = match m {
                    Member::Method { attributes, body, .. }
                    | Member::Constructor { attributes, body, .. }
                    | Member::Destructor { attributes, body, .. } => (attributes, body),
                    _ => continue,
                };
                let mut count = |e: &Expr| {
                    walk_exprs(e, &mut |x| {
                        if let Some(k) = call_of(x) {
                            *calls.entry(k).or_default() += 1;
                        }
                        true
                    })
                };
                match body {
                    MethodBody::Block(b) => {
                        for_each_stmt_expr(b, &mut |e| count(e));
                        if !is_comptime(attrs, src) {
                            place(b, &mut |at, e| {
                                let mut f = |x: &Expr| -> bool {
                                    if let Some(k) = call_of(x) {
                                        placed.entry(k).or_default().push((fi, at));
                                    }
                                    !matches!(x, Expr::Lambda { .. } | Expr::Block { .. })
                                };
                                walk_exprs(e, &mut f);
                            });
                        }
                    }
                    MethodBody::Expr(e) => count(e),
                    MethodBody::None => {}
                }
            }
        });
    }
    for (key, (fi, texts, removal)) in roots {
        let at = placed.remove(&key).unwrap_or_default();
        if at.len() != calls.get(&key).copied().unwrap_or(0) {
            continue; // a call the text cannot be put before: stays an error
        }
        out[fi].extend(removal);
        for (f, lo) in at {
            out[f].push((lo, lo, format!("{} ", texts.join(" "))));
        }
    }
    out
}

fn is_comptime(attrs: &[Attribute], src: &str) -> bool {
    attrs.iter().any(|a| {
        matches!(&a.name, AstType::Path { segments, .. } if segments.last().is_some_and(|s| s.name.text(src) == "Comptime"))
    })
}

/// Visit the statements of `s` that stand directly in a block, with each
/// expression they evaluate exactly once before anything nested in them.
fn place<'a>(s: &'a Stmt, f: &mut dyn FnMut(usize, &'a Expr)) {
    let Stmt::Block { stmts, .. } = s else {
        match s {
            Stmt::If { then, els, .. } => {
                place(then, f);
                if let Some(e) = els {
                    place(e, f);
                }
            }
            Stmt::While { body, .. } | Stmt::DoWhile { body, .. } | Stmt::For { body, .. } | Stmt::ForEach { body, .. } => {
                place(body, f)
            }
            Stmt::Switch { arms, .. } => place_all(arms.iter().flat_map(|a| &a.body), f),
            _ => {}
        }
        return;
    };
    place_all(stmts.iter(), f);
}

fn place_all<'a>(stmts: impl Iterator<Item = &'a Stmt>, f: &mut dyn FnMut(usize, &'a Expr)) {
    for st in stmts {
        let lo = st.span().lo as usize;
        match st {
            Stmt::Expr { expr, .. } => f(lo, expr),
            Stmt::Local { init: Some(e), .. } | Stmt::Return { value: Some(e), .. } => f(lo, e),
            Stmt::If { cond, .. } => f(lo, cond),
            Stmt::Switch { scrutinee, .. } => f(lo, scrutinee),
            Stmt::ForEach { iter, .. } => f(lo, iter),
            _ => {}
        }
        place(st, f);
    }
}

fn type_edits(
    td: &TypeDecl,
    src: &str,
    fi: usize,
    out: &mut Edits,
    roots: &mut HashMap<(String, String), (usize, Vec<String>, Edits)>,
) {
    for m in &td.members {
        let (attrs, mods, name, body) = match m {
            Member::Method { attributes, modifiers, name, body, .. } => (attributes, modifiers, Some(*name), body),
            Member::Constructor { attributes, modifiers, body, .. } | Member::Destructor { attributes, modifiers, body, .. } => {
                (attributes, modifiers, None, body)
            }
            _ => continue,
        };
        let MethodBody::Block(b) = body else { continue };
        let root_ok = is_comptime(attrs, src) && mods.iter().any(|(x, _)| *x == Modifier::Static);
        let mut texts = Vec::new();
        let mut removal = Vec::new();
        // A root text goes to the caller each time the method runs to it, so
        // only one in the body's own block counts.
        let top: Vec<usize> = match b {
            Stmt::Block { stmts, .. } => stmts.iter().map(|s| s.span().lo as usize).collect(),
            _ => Vec::new(),
        };
        place(b, &mut |lo, e| {
            let Some((root, text)) = mixin_call(e, src) else { return };
            if e.span().lo as usize != lo {
                return; // not a whole statement
            }
            let mut hi = e.span().hi as usize;
            if src[hi..].starts_with(';') {
                hi += 1;
            }
            let nl = "\n".repeat(src[lo..hi].matches('\n').count());
            if !root {
                out.push((lo, hi, text + &nl));
            } else if root_ok && name.is_some() && top.contains(&lo) {
                texts.push(text);
                removal.push((lo, hi, nl));
            }
        });
        if let Some(n) = name
            && !texts.is_empty()
        {
            roots.insert((td.name.text(src).to_string(), n.text(src).to_string()), (fi, texts, removal));
        }
    }
}

/// `Compiler.Mixin(<constant text>)` / `MixinRoot`: whether it is the root
/// form, and the text on one line. `None` for text that is not constant or
/// does not parse as statements.
fn mixin_call(e: &Expr, src: &str) -> Option<(bool, String)> {
    let Expr::Call { callee, args, .. } = e else { return None };
    let Expr::Member { base, name, .. } = &**callee else { return None };
    let b = base.span().text(src);
    if b != "Compiler" && !b.ends_with(".Compiler") {
        return None;
    }
    let root = match name.text(src) {
        "Mixin" => false,
        "MixinRoot" => true,
        _ => return None,
    };
    let [arg] = args.as_slice() else { return None };
    let lit = match arg {
        Expr::Prefix { operand, .. } => match &**operand {
            Expr::Call { callee, args, .. } if callee.span().text(src) == "String" && args.len() == 1 => &args[0],
            _ => return None,
        },
        other => other,
    };
    let Expr::Str(sp) = lit else { return None };
    let text = decode_string_literal(sp.text(src));
    let (_, diags) = newbf_parser::parse_file(&format!("class __M {{ static void F() {{ {text}\n }} }}"), FileId(0));
    if !diags.is_empty() {
        return None;
    }
    let toks = newbf_lexer::lex(&text, FileId(0));
    let parts: Vec<&str> = toks
        .iter()
        .filter(|t| !t.kind.is_trivia() && t.kind != newbf_lexer::TokenKind::Eof)
        .map(|t| t.span.text(&text))
        .collect();
    Some((root, parts.join(" ")))
}
