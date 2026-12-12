//! N33: const generic parameters of methods, in the generator pre-pass.
//!
//! A generic method with a parameter constrained `where C : const int` (any
//! integer type after `const`) is copied once per value of `C` its calls
//! give, as a method of its own (`Name__newbf_c3`) in which `C` is the
//! literal, and the calls are renamed to it. The value comes from an
//! explicit argument (`M<3>(…)`, `M<const 3>(…)`, `M<float, 3>(…)`) or, for
//! `params float[C] vals`, from the number of arguments written for the
//! `params` (MethodCalls.bf's `AddFloats(1.0f, 2, 3)` gives `C = 3`). The
//! method's other generic parameters stay generic in the copy and are
//! inferred as before.
//!
//! **Decided:** a source copy, as the other pre-pass rewrites do, rather
//! than a value in the monomorph environment (which binds types only):
//! a sized array `float[C]` then is an ordinary `float[3]`. A call whose
//! const value is not a literal (`M<const N>` inside another generic) is
//! left alone and reports what it did before. Const generic types
//! (`class A<T, C> where C : const int`) are not done yet.

use std::collections::{HashMap, HashSet};

use newbf_lexer::{FileId, TokenKind};
use newbf_parser::{CompUnit, Expr, Item, Member, MethodBody, ParamModifier, TypeDecl, Type as AstType};

/// One generic method with const parameters.
struct CgMethod {
    file: usize,
    /// The method's source range.
    lo: usize,
    hi: usize,
    name_lo: usize,
    name_hi: usize,
    gparams: Vec<String>,
    is_const: Vec<bool>,
    /// The `<…>` list's range (`<` to `>` inclusive).
    glist: (usize, usize),
    /// The ranges of the `where C : const …` clauses to drop (from `where`).
    wheres: Vec<(usize, usize)>,
    /// `params T[C] x`: the parameter's index and `C`'s index in `gparams`.
    params_const: Option<(usize, usize)>,
    nparams: usize,
}

/// The edits per input file, by index.
pub(crate) fn const_generic_edits(inputs: &[(&str, &CompUnit)]) -> Vec<Vec<(usize, usize, String)>> {
    let mut out: Vec<Vec<(usize, usize, String)>> = vec![Vec::new(); inputs.len()];
    if !inputs.iter().any(|(s, _)| s.contains(": const")) {
        return out;
    }
    let mut methods: HashMap<String, Vec<CgMethod>> = HashMap::new();
    for (fi, (src, unit)) in inputs.iter().enumerate() {
        if src.contains(": const") {
            index_items(&unit.items, src, fi, &mut methods);
        }
    }
    if methods.is_empty() {
        return out;
    }
    let mut made: HashSet<(usize, usize, String)> = HashSet::new();
    for (fi, (src, unit)) in inputs.iter().enumerate() {
        let names = &methods;
        if !names.keys().any(|n| src.contains(n.as_str())) {
            continue;
        }
        let mut calls = Vec::new();
        visit_items(&unit.items, &mut |e| find_calls(e, src, names, &mut calls));
        for c in calls {
            let m = &methods[&c.name][c.which];
            let suffix: Vec<String> = c.values.iter().map(|v| v.replace('-', "m")).collect();
            let new_name = format!("{}__newbf_c{}", c.name, suffix.join("_"));
            out[fi].push((c.lo, c.hi, c.replace.replace('\u{1}', &new_name)));
            if made.insert((m.file, m.lo, new_name.clone())) {
                let text = clone_text(m, inputs[m.file].0, &new_name, &c.values);
                out[m.file].push((m.hi, m.hi, format!(" {text}")));
            }
        }
    }
    out
}

fn index_items(items: &[Item], src: &str, fi: usize, out: &mut HashMap<String, Vec<CgMethod>>) {
    for it in items {
        match it {
            Item::Namespace { body: Some(body), .. } => index_items(body, src, fi, out),
            Item::Type(td) => index_type(td, src, fi, out),
            _ => {}
        }
    }
}

fn index_type(td: &TypeDecl, src: &str, fi: usize, out: &mut HashMap<String, Vec<CgMethod>>) {
    for m in &td.members {
        match m {
            Member::Nested(inner) => index_type(inner, src, fi, out),
            Member::Method { span, name, generic_params, params, constraints, .. } if !generic_params.is_empty() => {
                let gparams: Vec<String> = generic_params.iter().map(|g| g.name.text(src).to_string()).collect();
                let mut is_const = vec![false; gparams.len()];
                let mut wheres = Vec::new();
                for w in constraints {
                    let Some(gi) = gparams.iter().position(|g| g == w.name.text(src)) else { continue };
                    let Some(first) = w.constraints.first() else { continue };
                    let between = src.get(w.name.hi as usize..first.span().lo as usize).unwrap_or("");
                    if !between.split(|c: char| !c.is_alphanumeric()).any(|t| t == "const") {
                        continue;
                    }
                    is_const[gi] = true;
                    let wlo = src[..w.span.lo as usize].rfind("where").filter(|&i| i >= span.lo as usize);
                    wheres.push((wlo.unwrap_or(w.span.lo as usize), w.span.hi as usize));
                }
                if !is_const.iter().any(|c| *c) {
                    continue;
                }
                let first = generic_params[0].span.lo as usize;
                let last = generic_params[generic_params.len() - 1].span.hi as usize;
                let Some(lt) = src[..first].rfind('<') else { continue };
                let Some(gt) = src[last..].find('>').map(|i| last + i + 1) else { continue };
                let params_const = params.iter().enumerate().find_map(|(i, p)| {
                    if !matches!(p.modifier, Some((ParamModifier::Params, _))) {
                        return None;
                    }
                    let AstType::Sized { size, .. } = &p.ty else { return None };
                    let Expr::Ident(n) = &**size else { return None };
                    let gi = gparams.iter().position(|g| g == n.text(src))?;
                    is_const[gi].then_some((i, gi))
                });
                out.entry(name.text(src).to_string()).or_default().push(CgMethod {
                    file: fi,
                    lo: span.lo as usize,
                    hi: span.hi as usize,
                    name_lo: name.lo as usize,
                    name_hi: name.hi as usize,
                    gparams,
                    is_const,
                    glist: (lt, gt),
                    wheres,
                    params_const,
                    nparams: params.len(),
                });
            }
            _ => {}
        }
    }
}

fn visit_items<'a>(items: &'a [Item], f: &mut dyn FnMut(&'a Expr)) {
    for it in items {
        match it {
            Item::Namespace { body: Some(body), .. } => visit_items(body, f),
            Item::Type(td) => visit_type(td, f),
            _ => {}
        }
    }
}

fn visit_type<'a>(td: &'a TypeDecl, f: &mut dyn FnMut(&'a Expr)) {
    for m in &td.members {
        let body = match m {
            Member::Nested(inner) => {
                visit_type(inner, f);
                continue;
            }
            Member::Method { body, .. } | Member::Constructor { body, .. } => body,
            _ => continue,
        };
        let mut g = |x: &'a Expr| -> bool {
            f(x);
            true
        };
        match body {
            MethodBody::Block(b) => crate::lower::for_each_stmt_expr(b, &mut |x| crate::lower::walk_exprs(x, &mut g)),
            MethodBody::Expr(e) => crate::lower::walk_exprs(e, &mut g),
            MethodBody::None => {}
        }
    }
}

struct Call {
    name: String,
    which: usize,
    values: Vec<String>,
    /// The range to replace and its text (`\u{1}` stands for the new name).
    lo: usize,
    hi: usize,
    replace: String,
}

/// An integer literal written as a const generic argument (`3`, `-45`,
/// `const 3`).
fn const_value(t: &AstType, src: &str) -> Option<String> {
    let text = match t {
        AstType::ConstArg { value, .. } => value.span().text(src),
        _ => t.span().text(src),
    };
    let v: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    v.parse::<i64>().ok().map(|n| n.to_string())
}

fn find_calls(e: &Expr, src: &str, methods: &HashMap<String, Vec<CgMethod>>, out: &mut Vec<Call>) {
    let Expr::Call { callee, args, .. } = e else { return };
    let (name_sp, gargs, whole) = match &**callee {
        Expr::Ident(n) => (*n, None, None),
        Expr::Member { name, .. } => (*name, None, None),
        Expr::Generic { span, base, args: ga } => match &**base {
            Expr::Ident(n) => (*n, Some(ga), Some((span, base))),
            Expr::Member { name, .. } => (*name, Some(ga), Some((span, base))),
            _ => return,
        },
        _ => return,
    };
    let name = name_sp.text(src);
    let Some(cands) = methods.get(name) else { return };
    for (which, m) in cands.iter().enumerate() {
        let mut values: Vec<Option<String>> = vec![None; m.gparams.len()];
        let mut rest = Vec::new();
        if let Some(ga) = gargs {
            if ga.len() != m.gparams.len() {
                continue;
            }
            for (i, t) in ga.iter().enumerate() {
                if m.is_const[i] {
                    values[i] = const_value(t, src);
                } else {
                    rest.push(t.span().text(src).to_string());
                }
            }
        } else if let Some((pi, gi)) = m.params_const {
            if args.len() < pi {
                continue;
            }
            values[gi] = Some((args.len() - pi).to_string());
        } else {
            continue;
        }
        if gargs.is_none() && args.len() + 1 < m.nparams {
            continue;
        }
        let vals: Vec<String> = match m.is_const.iter().zip(&values).filter(|(c, _)| **c).map(|(_, v)| v.clone()).collect() {
            Some(v) => v,
            None => continue,
        };
        let (lo, hi, replace) = match whole {
            None => (name_sp.lo as usize, name_sp.hi as usize, "\u{1}".to_string()),
            Some((span, base)) => {
                let bt = &src[base.span().lo as usize..name_sp.lo as usize];
                let r = if rest.is_empty() { format!("{bt}\u{1}") } else { format!("{bt}\u{1}<{}>", rest.join(", ")) };
                (span.lo as usize, span.hi as usize, r)
            }
        };
        out.push(Call { name: name.to_string(), which, values: vals, lo, hi, replace });
        return;
    }
}

/// The method's text with `C` bound: renamed, the const parameters out of
/// its `<…>` list and `where` clauses, each use of `C` the literal.
fn clone_text(m: &CgMethod, src: &str, new_name: &str, values: &[String]) -> String {
    let mut binds: HashMap<&str, String> = HashMap::new();
    let mut k = 0;
    let mut kept = Vec::new();
    for (i, g) in m.gparams.iter().enumerate() {
        if m.is_const[i] {
            let v = &values[k];
            k += 1;
            binds.insert(g.as_str(), if v.starts_with('-') { format!("({v})") } else { v.clone() });
        } else {
            kept.push(g.clone());
        }
    }
    let mut edits: Vec<(usize, usize, String)> = vec![(m.name_lo, m.name_hi, new_name.to_string())];
    edits.push((m.glist.0, m.glist.1, if kept.is_empty() { String::new() } else { format!("<{}>", kept.join(", ")) }));
    for &(lo, hi) in &m.wheres {
        edits.push((lo, hi, String::new()));
    }
    let body = &src[m.lo..m.hi];
    for t in newbf_lexer::lex(body, FileId(0)) {
        let (lo, hi) = (m.lo + t.span.lo as usize, m.lo + t.span.hi as usize);
        if t.kind == TokenKind::LineComment {
            edits.push((lo, hi, " ".to_string()));
            continue;
        }
        if t.kind != TokenKind::Ident {
            continue;
        }
        if edits.iter().any(|&(a, b, _)| lo >= a && hi <= b && a < b) {
            continue;
        }
        if let Some(v) = binds.get(&src[lo..hi]) {
            edits.push((lo, hi, v.clone()));
        }
    }
    edits.sort_by_key(|e| (e.0, e.1));
    let mut text = String::new();
    let mut cur = m.lo;
    for (lo, hi, t) in edits {
        if lo < cur {
            continue;
        }
        text.push_str(&src[cur..lo]);
        text.push_str(&t);
        cur = hi;
    }
    text.push_str(&src[cur..m.hi]);
    // One line, so the lines after the method keep their numbers.
    text.replace(['\n', '\r'], " ")
}
