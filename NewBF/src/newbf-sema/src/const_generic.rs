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

use crate::fxmap::{HashMap, HashSet};

use newbf_lexer::{FileId, TokenKind};
use newbf_parser::{CompUnit, Expr, Item, Member, MethodBody, ParamModifier, TypeDecl, Type as AstType};

/// One generic method with const parameters.
struct CgMethod {
    file: usize,
    /// N41: its type, without what a copy of that type has after its name,
    /// and the methods copied into it so far.
    owner: String,
    has: std::rc::Rc<Vec<String>>,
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
    /// N45: the last takes any number (`params Span<T> rest`).
    variadic: bool,
    /// N35: value parameters whose type is a const parameter (`C expr` with
    /// `where C : const String`): index, index in `gparams`, the type's and
    /// the name's range, the type behind `const`.
    vals: Vec<ValParam>,
}

struct ValParam {
    index: usize,
    gi: usize,
    ty: (usize, usize),
    name: (usize, usize),
    real: String,
}

/// The edits per input file, by index.
pub(crate) fn const_generic_edits(inputs: &[(&str, &CompUnit)]) -> Vec<Vec<(usize, usize, String)>> {
    let mut out: Vec<Vec<(usize, usize, String)>> = vec![Vec::new(); inputs.len()];
    if !inputs.iter().any(|(s, _)| s.contains(": const")) {
        return out;
    }
    let mut methods: HashMap<String, Vec<CgMethod>> = HashMap::default();
    for (fi, (src, unit)) in inputs.iter().enumerate() {
        if src.contains(": const") {
            index_items(&unit.items, src, fi, &mut methods);
        }
    }
    if methods.is_empty() {
        return out;
    }
    let mut made: HashSet<(usize, usize, String)> = HashSet::default();
    for (fi, (src, unit)) in inputs.iter().enumerate() {
        let names = &methods;
        if !names.keys().any(|n| src.contains(n.as_str())) {
            continue;
        }
        let mut calls = Vec::new();
        visit_items(&unit.items, &mut |e| find_calls(e, src, names, &mut calls));
        for c in calls {
            let m = &methods[&c.name][c.which];
            let suffix: Vec<String> = c.values.iter().map(|v| crate::const_type::suffix_of(v)).collect();
            let new_name = format!("{}__newbf_c{}", c.name, suffix.join("_"));
            out[fi].push((c.lo, c.hi, c.replace.replace('\u{1}', &new_name)));
            // N41: in every copy of its type (`a.Mul<2>(b)` of a `Matrix<2, 3>`).
            let alike = methods[&c.name].iter().filter(|o| o.owner == m.owner && o.gparams == m.gparams && o.nparams == m.nparams);
            for m in alike {
                if !m.has.contains(&new_name) && made.insert((m.file, m.lo, new_name.clone())) {
                    let text = clone_text(m, inputs[m.file].0, &new_name, &c.values);
                    out[m.file].push((m.hi, m.hi, format!(" {text}")));
                }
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
    let owner = td.name.text(src).split("__newbf_c").next().unwrap_or_default();
    let has = td.members.iter().filter_map(|m| match m {
        Member::Method { name, .. } => Some(name.text(src)).filter(|n| n.contains("__newbf_c")).map(str::to_string),
        _ => None,
    });
    let has = std::rc::Rc::new(has.collect::<Vec<_>>());
    for m in &td.members {
        match m {
            Member::Nested(inner) => index_type(inner, src, fi, out),
            Member::Method { span, name, generic_params, params, constraints, .. } if !generic_params.is_empty() => {
                let gparams: Vec<String> = generic_params.iter().map(|g| g.name.text(src).to_string()).collect();
                let mut is_const = vec![false; gparams.len()];
                let mut wheres = Vec::new();
                let mut real = vec![String::new(); gparams.len()];
                for w in constraints {
                    let Some(gi) = gparams.iter().position(|g| g == w.name.text(src)) else { continue };
                    let Some(first) = w.constraints.first() else { continue };
                    let between = src.get(w.name.hi as usize..first.span().lo as usize).unwrap_or("");
                    if !between.split(|c: char| !c.is_alphanumeric()).any(|t| t == "const") {
                        continue;
                    }
                    is_const[gi] = true;
                    real[gi] = first.span().text(src).to_string();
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
                let vals = params
                    .iter()
                    .enumerate()
                    .filter_map(|(index, p)| {
                        let gi = gparams.iter().position(|g| g == p.ty.span().text(src)).filter(|&gi| is_const[gi])?;
                        let (t, n) = (p.ty.span(), p.name?);
                        Some(ValParam {
                            index,
                            gi,
                            ty: (t.lo as usize, t.hi as usize),
                            name: (n.lo as usize, n.hi as usize),
                            real: real[gi].clone(),
                        })
                    })
                    .collect();
                out.entry(name.text(src).to_string()).or_default().push(CgMethod {
                    file: fi,
                    owner: owner.to_string(),
                    has: has.clone(),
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
                    variadic: params.last().is_some_and(|p| matches!(p.modifier, Some((ParamModifier::Params, _)))),
                    vals,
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

/// A constant written as a const generic argument (`3`, `const -45`, `"+"`).
fn const_value(t: &AstType, src: &str) -> Option<String> {
    let text = match t {
        AstType::ConstArg { value, .. } => value.span().text(src),
        _ => t.span().text(src),
    };
    crate::const_type::const_value_text(text)
}

/// N35: the value of a const parameter given by a literal value argument.
fn literal_value(e: &Expr, src: &str) -> Option<String> {
    // (N45: `F((-4))`, as a copy has its `V`.)
    let e = match e {
        Expr::Paren { inner, .. } => inner,
        e => e,
    };
    let lit = match e {
        Expr::Unary { operand, .. } => &**operand,
        e => e,
    };
    matches!(lit, Expr::Int(_) | Expr::Str(_) | Expr::Bool(_))
        .then(|| crate::const_type::const_value_text(e.span().text(src)))
        .flatten()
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
        } else if !m.vals.is_empty() && (args.len() == m.nparams || m.variadic && args.len() + 1 >= m.nparams && m.vals.iter().all(|p| p.index + 1 < m.nparams)) {
            for p in &m.vals {
                values[p.gi] = literal_value(&args[p.index], src);
            }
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
                let bt = src.get(base.span().lo as usize..name_sp.lo as usize).unwrap_or("");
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
    let mut binds: HashMap<&str, String> = HashMap::default();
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
    // N35: a value parameter of a const parameter's type has that constant's
    // type, and its name in the body is the constant.
    for p in &m.vals {
        edits.push((p.ty.0, p.ty.1, p.real.clone()));
        edits.push((p.name.0, p.name.1, src[p.name.0..p.name.1].to_string()));
        if let Some(v) = binds.get(m.gparams[p.gi].as_str()).cloned() {
            binds.insert(&src[p.name.0..p.name.1], v);
        }
    }
    let body = &src[m.lo..m.hi];
    let mut prev = TokenKind::Eof;
    for t in newbf_lexer::lex(body, FileId(0)) {
        let before = prev;
        if !t.kind.is_trivia() {
            prev = t.kind;
        }
        let (lo, hi) = (m.lo + t.span.lo as usize, m.lo + t.span.hi as usize);
        if t.kind == TokenKind::LineComment {
            edits.push((lo, hi, " ".to_string()));
            continue;
        }
        // N45: `{C}` in a `$"…"`.
        if t.kind == TokenKind::InterpStr {
            let mut text = src[lo..hi].to_string();
            for (name, v) in &binds {
                let hole = format!("{{{name}}}");
                let mut from = 0;
                while let Some(i) = text[from..].find(&hole).map(|i| from + i) {
                    let twice = text[..i].len() - text[..i].trim_end_matches('{').len();
                    from = i + hole.len();
                    if twice % 2 == 0 {
                        text.replace_range(i + 1..from - 1, v);
                        from = i + v.len() + 2;
                    }
                }
            }
            edits.push((lo, hi, text));
            continue;
        }
        if t.kind != TokenKind::Ident || matches!(before, TokenKind::Dot | TokenKind::QuestionDot) {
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
    // (N47: in a half-written one the last may go past its end.)
    text.push_str(src.get(cur..m.hi).unwrap_or(""));
    // One line, so the lines after the method keep their numbers.
    text.replace(['\n', '\r'], " ")
}
