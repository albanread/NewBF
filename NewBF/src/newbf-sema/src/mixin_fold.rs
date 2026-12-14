//! N34: `Compiler.Mixin("text")`, in the generator pre-pass. The call is
//! replaced by the statements in its text, which see and declare the
//! method's locals as if written there (upstream compiles the text at the
//! call). `Compiler.MixinRoot("text")` in a static `[Comptime]` method puts
//! its text into the code that calls the method: before the statement the
//! call is in, as upstream emits it when the call is evaluated.
//!
//! The text is a string literal, or `scope String(…)` of one, and must parse
//! as statements. A `MixinRoot` whose method is called where a statement
//! cannot be put before the call (a loop's condition, a lambda, another
//! `[Comptime]` method) stays an error.
//!
//! N35: `Compiler.Mixin(expr)` of any other text, as
//! `Compiler.Mixin(GetMathString<T, T2>(expr))`, is computed by a generator of
//! its own ([`computed_edits`]): a static `[Comptime]` method beside the one
//! that holds the call, `__newbf_mx_<hash>_<n><T, T2>()`, hands `expr` to the
//! compiler, and the call becomes a call of it. The emission loop runs it
//! (once per instance) and lowers the program again with the text known.
//!
//! **Decided:** in a method that is not generic the text then takes the
//! call's place in the source, as a literal's does; in a generic one each
//! instance has a text of its own, so it is lowered in the instance, where a
//! lambda or a generic type the program uses nowhere else is an error. `expr`
//! cannot use the method's locals or parameters, which have no value at
//! compile time.

use crate::fxmap::HashMap;

use newbf_lexer::FileId;
use newbf_parser::{Attribute, CompUnit, Expr, InterpPart, Member, MethodBody, Modifier, Stmt, Type as AstType, TypeDecl};

use crate::const_type::each_type;
use crate::lower::{decode_string_literal, for_each_stmt_expr, walk_exprs};

type Edits = Vec<(usize, usize, String)>;

pub(crate) fn mixin_edits(inputs: &[(&str, &CompUnit)]) -> Vec<Edits> {
    let mut out: Vec<Edits> = vec![Vec::new(); inputs.len()];
    if !inputs.iter().any(|(s, _)| s.contains("Compiler.Mixin")) {
        return out;
    }
    // `(type, method)` to its root texts and the edits that take them out.
    let mut roots: HashMap<(String, String), (usize, Vec<String>, Edits)> = HashMap::default();
    for (fi, (src, unit)) in inputs.iter().enumerate() {
        if src.contains("Compiler.Mixin") {
            each_type(&unit.items, &mut |td| type_edits(td, src, fi, &mut out[fi], &mut roots));
        }
    }
    if roots.is_empty() {
        return out;
    }
    // Every call of a root method, and those a statement can go before.
    let mut calls: HashMap<(String, String), usize> = HashMap::default();
    let mut placed: HashMap<(String, String), Vec<(usize, usize)>> = HashMap::default();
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
        // N45: and one in a lambda.
        for_each_stmt_expr(b, &mut |e| {
            walk_exprs(e, &mut |x| {
                if let Expr::Lambda { body, .. } = x {
                    place(body, &mut |lo, e| {
                        if let Some((false, text)) = mixin_call(e, src)
                            && e.span().lo as usize == lo
                            && !out.iter().any(|o| o.0 == lo)
                        {
                            let hi = e.span().hi as usize;
                            let hi = hi + usize::from(src[hi..].starts_with(';'));
                            out.push((lo, hi, text + &"\n".repeat(src[lo..hi].matches('\n').count())));
                        }
                    });
                }
                true
            });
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
            e @ Expr::Interp { .. } => e,
            _ => return None,
        },
        other => other,
    };
    let text = match lit {
        Expr::Str(sp) => decode_string_literal(sp.text(src)),
        // N45: `scope $"b += {12};"`, as a copy of a method with a const
        // parameter has it.
        Expr::Interp { parts, .. } => {
            let part = |p: &InterpPart| match p {
                InterpPart::Lit(t) => Some(t.clone()),
                InterpPart::Hole(e) if matches!(&**e, Expr::Int(_)) => Some(e.span().text(src).to_string()),
                InterpPart::Hole(_) => None,
            };
            parts.iter().map(part).collect::<Option<String>>()?
        }
        _ => return None,
    };
    // (N49: what `#if` leaves out of it here; on one line nothing could.)
    let text = crate::live_text(&text, e.span().file).ok()?;
    let (_, diags) = newbf_parser::parse_file(&format!("class __M {{ static void F() {{ {text}\n }} }}"), FileId(0));
    if !diags.is_empty() {
        return None;
    }
    Some((root, one_line(&text)))
}

/// The name every computed mixin's generator starts with.
pub const COMPUTED: &str = "__newbf_mx_";

/// N35: the generators of `Compiler.Mixin(expr)` (see the module docs).
/// `text_of` is the text of a generator that has run, by its name.
pub(crate) fn computed_edits(inputs: &[(&str, &CompUnit)], text_of: &dyn Fn(&str) -> Option<String>) -> Vec<Edits> {
    let mut out: Vec<Edits> = vec![Vec::new(); inputs.len()];
    // The methods the texts call, whose `return scope …` must outlive them.
    let mut callees: Vec<String> = Vec::new();
    for (fi, (src, unit)) in inputs.iter().enumerate() {
        if src.contains("Compiler.Mixin") {
            let mut seen = HashMap::default();
            computed_items(&unit.items, src, fi, text_of, &mut seen, &mut out[fi], &mut callees);
        }
    }
    if callees.is_empty() {
        return out;
    }
    for (fi, (src, unit)) in inputs.iter().enumerate() {
        each_type(&unit.items, &mut |td| {
            for m in &td.members {
                let Member::Method { name, body, .. } = m else { continue };
                if !callees.iter().any(|c| c == name.text(src)) {
                    continue;
                }
                let mut fix = |e: &Expr| {
                    if let Expr::Prefix { kw: newbf_parser::PrefixKw::Scope, span, .. } = e {
                        out[fi].push((span.lo as usize, span.lo as usize + "scope".len(), "new".to_string()));
                    }
                };
                match body {
                    MethodBody::Expr(e) => fix(e),
                    MethodBody::Block(b) => returns(b, &mut fix),
                    MethodBody::None => {}
                }
            }
        });
    }
    out
}

/// Every `return` value of a body.
pub(crate) fn returns(s: &Stmt, f: &mut dyn FnMut(&Expr)) {
    match s {
        Stmt::Block { stmts, .. } => stmts.iter().for_each(|s| returns(s, f)),
        Stmt::Return { value: Some(e), .. } => f(e),
        Stmt::If { then, els, .. } => {
            returns(then, f);
            if let Some(e) = els {
                returns(e, f);
            }
        }
        Stmt::Switch { arms, .. } => arms.iter().flat_map(|a| &a.body).for_each(|s| returns(s, f)),
        Stmt::While { body, .. } | Stmt::DoWhile { body, .. } | Stmt::For { body, .. } | Stmt::ForEach { body, .. } => {
            returns(body, f)
        }
        _ => {}
    }
}

fn computed_items(
    items: &[newbf_parser::Item],
    src: &str,
    fi: usize,
    text_of: &dyn Fn(&str) -> Option<String>,
    seen: &mut HashMap<u64, usize>,
    out: &mut Edits,
    callees: &mut Vec<String>,
) {
    use newbf_parser::Item;
    for it in items {
        match it {
            Item::Namespace { body: Some(b), .. } => computed_items(b, src, fi, text_of, seen, out, callees),
            Item::Type(td) => computed_type(td, src, fi, false, text_of, seen, out, callees),
            _ => {}
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn computed_type(
    td: &TypeDecl,
    src: &str,
    fi: usize,
    generic: bool,
    text_of: &dyn Fn(&str) -> Option<String>,
    seen: &mut HashMap<u64, usize>,
    out: &mut Edits,
    callees: &mut Vec<String>,
) {
    let generic = generic || !td.generic_params.is_empty();
    for m in &td.members {
        let (span, gparams, name, body) = match m {
            Member::Nested(inner) => {
                computed_type(inner, src, fi, generic, text_of, seen, out, callees);
                continue;
            }
            Member::Method { span, generic_params, name, body, .. } => (span, &generic_params[..], name.text(src), body),
            Member::Constructor { span, body, .. } => (span, &[][..], "this", body),
            Member::Destructor { span, body, .. } => (span, &[][..], "~this", body),
            _ => continue,
        };
        let MethodBody::Block(b) = body else { continue };
        place(b, &mut |lo, e| {
            if e.span().lo as usize != lo {
                return;
            }
            let Some(arg) = computed_call(e, src) else { return };
            walk_exprs(arg, &mut |x| {
                if let Expr::Call { callee, .. } = x {
                    let mut c = &**callee;
                    while let Expr::Generic { base, .. } = c {
                        c = base;
                    }
                    match c {
                        Expr::Ident(n) | Expr::Member { name: n, .. } => callees.push(n.text(src).to_string()),
                        _ => {}
                    }
                }
                true
            });
            // Named by where it stands and what it says, so that the name is
            // the same in every emission round.
            let text = arg.span().text(src);
            let h = format!("{fi} {} {name} {text}", td.name.text(src))
                .bytes()
                .fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
            let n = seen.entry(h).or_default();
            *n += 1;
            let gen_name = format!("{COMPUTED}{h:016x}_{n}");
            let hi = e.span().hi as usize;
            let known = if generic || !gparams.is_empty() { None } else { text_of(&gen_name) };
            if let Some(t) = known {
                let nl = "\n".repeat(src[lo..hi].matches('\n').count());
                let end = hi + usize::from(src[hi..].starts_with(';'));
                out.push((lo, end, one_line(&t) + &nl));
                return;
            }
            let ps: Vec<&str> = gparams.iter().map(|g| g.name.text(src)).collect();
            let g = if ps.is_empty() { String::new() } else { format!("<{}>", ps.join(", ")) };
            out.push((lo, hi, format!("{gen_name}{g}(){}", "\n".repeat(src[lo..hi].matches('\n').count()))));
            let at = span.hi as usize;
            // A generic `[Comptime]` method has no instances: the emission
            // loop drops this one by its name.
            let attr = if g.is_empty() { "[Comptime] " } else { "" };
            out.push((at, at, format!(" {attr}static void {gen_name}{g}() {{ Compiler.__MixinText({}); }}", text.replace('\n', " "))));
        });
    }
}

/// `expr` of a `Compiler.Mixin(expr)`.
fn computed_call<'a>(e: &'a Expr, src: &str) -> Option<&'a Expr> {
    let Expr::Call { callee, args, .. } = e else { return None };
    let Expr::Member { base, name, .. } = &**callee else { return None };
    let b = base.span().text(src);
    if name.text(src) != "Mixin" || (b != "Compiler" && !b.ends_with(".Compiler")) {
        return None;
    }
    match args.as_slice() {
        // Literal text that got here does not parse: the ordinary error.
        [Expr::Str(_)] => None,
        [arg] => Some(arg),
        _ => None,
    }
}

/// `text` without comments and line ends, so later lines keep their numbers.
fn one_line(text: &str) -> String {
    let toks = newbf_lexer::lex(text, FileId(0));
    let parts: Vec<&str> = toks
        .iter()
        .filter(|t| !t.kind.is_trivia() && t.kind != newbf_lexer::TokenKind::Eof)
        .map(|t| t.span.text(text))
        .collect();
    parts.join(" ")
}
