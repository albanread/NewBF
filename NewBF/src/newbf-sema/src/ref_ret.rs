//! N35: methods and properties that return a reference (`static ref int
//! Val => ref sVal;`, `ref T At(int i) { return ref mItems[i]; }`), in the
//! source pre-pass: the member returns a `T*` (`return ref x` is `return &x`)
//! and each use of it is read through, `(*obj.At(2))`, which is a value and a
//! place alike: `obj.At(2) += 3`, `ref obj.At(2)`.
//!
//! **Decided:** a source rewrite, found by name. A name that is also an
//! ordinary member of any type in the program (or of corlib) is left as it
//! is and gets a method beside it that gives the place (`places`); so does an indexer. The setter of such a
//! property is dropped: an assignment goes through the reference.

use crate::fxmap::HashSet;

use newbf_parser::{Accessor, AccessorKind, CompUnit, Expr, Member, MethodBody, Modifier, PrefixKw, Stmt, TypeDecl};

use crate::const_type::each_type;
use crate::lower::{for_each_stmt_expr, is_ref_auto_prop, walk_exprs};
use crate::mixin_fold::returns;

type Edits = Vec<(usize, usize, String)>;

pub(crate) fn ref_return_edits(inputs: &[(&str, &CompUnit)]) -> Vec<Edits> {
    let mut out: Vec<Edits> = vec![Vec::new(); inputs.len()];
    let (mut props, mut methods): (HashSet<&str>, HashSet<&str>) = Default::default();
    for (src, unit) in inputs {
        if src.contains("ref ") {
            each_type(&unit.items, &mut |td| {
                for m in &td.members {
                    match ref_member(m) {
                        Some(true) => props.insert(name_of(m, src)),
                        Some(false) => methods.insert(name_of(m, src)),
                        None => false,
                    };
                }
            });
        }
    }
    let (all_props, all_methods) = (props.clone(), methods.clone());
    let any = !props.is_empty() || !methods.is_empty();
    for (src, unit) in inputs.iter().filter(|_| any) {
        each_type(&unit.items, &mut |td| {
            for m in &td.members {
                let n = name_of(m, src);
                match ref_member(m) {
                    Some(true) => methods.remove(n),
                    Some(false) => props.remove(n),
                    None => props.remove(n) | methods.remove(n),
                };
            }
        });
    }
    // N42: `q?.Place` is no place: the getter that gives the value is asked.
    let asked = |n: &str| inputs.iter().any(|(src, _)| src.contains(&format!("?.{n}")));
    props.retain(|n| !asked(n));
    methods.retain(|n| !asked(n));
    for (fi, (src, unit)) in inputs.iter().enumerate() {
        if src.contains("ref ") {
            each_type(&unit.items, &mut |td| places(td, src, (&all_props, &all_methods), (&props, &methods), &mut out[fi]));
        }
    }
    for (fi, (src, unit)) in inputs.iter().enumerate() {
        if !props.iter().chain(&methods).any(|n| src.contains(n)) {
            continue;
        }
        each_type(&unit.items, &mut |td| type_edits(td, src, &props, &methods, &mut out[fi]));
    }
    out
}

/// N37: an indexer that returns a reference (`ref T this[int i]`) gets a
/// method beside it, `T* ref_this(int i)`, that gives the place: `l[0].x = 7`,
/// `l[0].Inc()` and `ref l[0]` go through it (`Lowerer::ref_index`).
/// N40: so does a property or a method whose name other types use too
/// (`ref_First`).
fn places(td: &TypeDecl, src: &str, all: (&HashSet<&str>, &HashSet<&str>), done: (&HashSet<&str>, &HashSet<&str>), out: &mut Edits) {
    if td.kind == newbf_parser::TypeKind::Interface {
        return;
    }
    for m in &td.members {
        let (span, modifiers, ty, params, name, body) = match m {
            Member::Property { span, modifiers, ty, accessors, index_params, name, .. } => {
                let Some(get) = accessors.iter().find(|a| a.kind == AccessorKind::Get) else { continue };
                let name = if index_params.is_empty() { name.text(src) } else { "this" };
                if index_params.is_empty() && (ref_member(m).is_none() || done.0.contains(name)) {
                    continue;
                }
                (span, [&modifiers[..], &get.modifiers[..]].concat(), ty, index_params, name, &get.body)
            }
            Member::Method { span, modifiers, return_ty, name, params, body, generic_params, .. }
                if generic_params.is_empty() && !done.1.contains(name.text(src)) =>
            {
                (span, modifiers.clone(), return_ty, params, name.text(src), body)
            }
            _ => continue,
        };
        let has = |m: Modifier| modifiers.iter().any(|(x, _)| *x == m);
        if !has(Modifier::Ref) || has(Modifier::Static) {
            continue;
        }
        let mut refs: Vec<usize> = Vec::new();
        let mut address = |e: &Expr| {
            if let Expr::Prefix { kw: PrefixKw::Ref, span, .. } = e {
                refs.push(span.lo as usize);
            }
        };
        let whole = body;
        let (body, arrow) = match body {
            MethodBody::Expr(e) => {
                address(e);
                (e.span(), true)
            }
            MethodBody::Block(s) => {
                returns(s, &mut address);
                (s.span(), false)
            }
            MethodBody::None => continue,
        };
        // N40: what it asks of other such members is a place too.
        let mut edits: Edits = refs.iter().map(|&lo| (lo, lo + "ref".len(), "&".to_string())).collect();
        let own: HashSet<&str> = td
            .members
            .iter()
            .filter(|m| ref_member(m).is_some())
            .map(|m| name_of(m, src))
            .filter(|n| !done.0.contains(n) && !done.1.contains(n))
            .collect();
        let mut asked = |e: &Expr| {
            uses(e, src, done.0, done.1, &mut edits);
            walk_exprs(e, &mut |x| {
                let n = match x {
                    Expr::Ident(n) if all.0.contains(n.text(src)) => *n,
                    Expr::Call { callee, .. } => match &**callee {
                        Expr::Ident(n) if all.1.contains(n.text(src)) => *n,
                        _ => return true,
                    },
                    _ => return true,
                };
                if own.contains(n.text(src)) {
                    let (lo, hi) = (x.span().lo as usize, x.span().hi as usize);
                    edits.push((lo, lo, "(*ref_".to_string()));
                    edits.push((hi, hi, if matches!(x, Expr::Ident(_)) { "())" } else { ")" }.to_string()));
                }
                true
            });
        };
        match whole {
            MethodBody::Expr(e) => asked(e),
            MethodBody::Block(s) => for_each_stmt_expr(s, &mut asked),
            MethodBody::None => {}
        }
        edits.sort_by_key(|e| e.0);
        let mut copy = String::new();
        let mut at = body.lo as usize;
        for (lo, hi, text) in edits {
            // (N47: one within another, of a half-written body.)
            if lo < at {
                continue;
            }
            copy.push_str(&src[at..lo]);
            copy.push_str(&text);
            at = hi;
        }
        copy.push_str(src.get(at..body.hi as usize).unwrap_or(""));
        let params: Vec<&str> = params.iter().map(|p| p.span.text(src)).collect();
        let mutates = has(Modifier::Mut);
        let hi = span.hi as usize;
        let code = format!(
            " public {}* ref_{name}({}) {}{}{}",
            ty.span().text(src),
            params.join(", "),
            if mutates { "mut " } else { "" },
            if arrow { "=> " } else { "" },
            copy.replace('\n', " "),
        );
        // A line comment would swallow the rest of the one line.
        if !code.contains("//") {
            // The getter itself gives the value.
            out.extend(refs.iter().map(|&lo| (lo, lo + "ref".len(), String::new())));
            out.push((hi, hi, format!("{code}{}", if arrow { ";" } else { "" })));
        }
    }
}

/// Whether `m` returns a reference: a property (`true`) or a method.
fn ref_member(m: &Member) -> Option<bool> {
    let is_ref = |ms: &[(Modifier, _)]| ms.iter().any(|(x, _)| *x == Modifier::Ref);
    match m {
        Member::Property { modifiers, accessors, index_params, .. } => {
            (is_ref(modifiers) && index_params.is_empty() && !is_ref_auto_prop(modifiers, accessors)).then_some(true)
        }
        Member::Method { modifiers, .. } => is_ref(modifiers).then_some(false),
        _ => None,
    }
}

fn name_of<'a>(m: &Member, src: &'a str) -> &'a str {
    match m {
        Member::Property { name, .. } | Member::Method { name, .. } | Member::Field { name, .. } => name.text(src),
        _ => "",
    }
}

fn type_edits(td: &TypeDecl, src: &str, props: &HashSet<&str>, methods: &HashSet<&str>, out: &mut Edits) {
    for m in &td.members {
        let named = props.contains(name_of(m, src)) || methods.contains(name_of(m, src));
        let mut bodies: Vec<&MethodBody> = Vec::new();
        match m {
            Member::Method { modifiers, return_ty, body, .. } => {
                if named {
                    to_pointer(modifiers, return_ty.span().hi as usize, out);
                }
                bodies.push(body);
            }
            Member::Property { modifiers, ty, accessors, .. } => {
                if named {
                    to_pointer(modifiers, ty.span().hi as usize, out);
                }
                for a in accessors {
                    if named && a.kind == AccessorKind::Set && accessors.len() > 1 {
                        drop_accessor(a, src, out);
                    } else {
                        bodies.push(&a.body);
                    }
                }
            }
            Member::Constructor { body, .. } | Member::Destructor { body, .. } => bodies.push(body),
            Member::Field { init: Some(e), .. } => uses(e, src, props, methods, out),
            _ => {}
        }
        for b in bodies {
            let mut address = |e: &Expr| {
                if let Expr::Prefix { kw: PrefixKw::Ref, span, .. } = e {
                    out.push((span.lo as usize, span.lo as usize + "ref".len(), "&".to_string()));
                }
            };
            match b {
                MethodBody::Expr(e) => {
                    if named {
                        address(e);
                    }
                    uses(e, src, props, methods, out);
                }
                MethodBody::Block(s) => {
                    if named {
                        returns(s, &mut address);
                    }
                    stmt_uses(s, src, props, methods, out);
                }
                MethodBody::None => {}
            }
        }
    }
}

fn to_pointer(modifiers: &[(Modifier, newbf_lexer::Span)], ty_end: usize, out: &mut Edits) {
    for (m, sp) in modifiers {
        if *m == Modifier::Ref {
            out.push((sp.lo as usize, sp.hi as usize, String::new()));
        }
    }
    out.push((ty_end, ty_end, "*".to_string()));
}

fn drop_accessor(a: &Accessor, src: &str, out: &mut Edits) {
    let (lo, mut hi) = (a.span.lo as usize, a.span.hi as usize);
    let rest = &src[hi..];
    if rest.trim_start().starts_with(';') {
        hi += rest.find(';').unwrap_or(0) + 1;
    }
    out.push((lo, hi, "\n".repeat(src[lo..hi].matches('\n').count())));
}

fn stmt_uses(s: &Stmt, src: &str, props: &HashSet<&str>, methods: &HashSet<&str>, out: &mut Edits) {
    for_each_stmt_expr(s, &mut |e| uses(e, src, props, methods, out));
}

fn uses(e: &Expr, src: &str, props: &HashSet<&str>, methods: &HashSet<&str>, out: &mut Edits) {
    // (`R!(a)` calls a mixin, whatever else is called `R`.)
    let mut mixins = Vec::new();
    walk_exprs(e, &mut |x| {
        if let Expr::MixinCall { callee, .. } = x {
            mixins.push(callee.span().lo);
        }
        true
    });
    let mut f = |x: &Expr| {
        let hit = match x {
            Expr::Ident(n) if mixins.contains(&n.lo) => false,
            Expr::Ident(n) | Expr::Member { name: n, conditional: false, .. } => props.contains(n.text(src)),
            Expr::Call { callee, .. } => {
                let mut c = &**callee;
                while let Expr::Generic { base, .. } = c {
                    c = base;
                }
                matches!(c, Expr::Ident(n) | Expr::Member { name: n, conditional: false, .. } if methods.contains(n.text(src)))
            }
            _ => false,
        };
        if hit {
            let sp = x.span();
            out.push((sp.lo as usize, sp.lo as usize, "(*".to_string()));
            out.push((sp.hi as usize, sp.hi as usize, ")".to_string()));
        }
        true
    };
    walk_exprs(e, &mut f);
}
