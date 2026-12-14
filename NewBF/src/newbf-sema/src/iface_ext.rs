//! N40: extensions moved to where lowering finds their members.
//!
//! An extension of an interface (`extension IShape { public int Twice()
//! => Area() * 2; }`), in the source pre-pass: its members are moved into the
//! interface, where a method with a body is a default one.
//!
//! An extension with a `where` of its own, or of a name more than one
//! interface has, is left where it is.

use newbf_parser::{CompUnit, Expr, Item, Member, MethodBody, Modifier, TypeDecl, TypeKind};

use crate::const_type::each_type;
use crate::lower::{for_each_stmt_expr, for_each_stmt_expr_deep, walk_exprs};

type Edits = Vec<(usize, usize, String)>;

pub(crate) fn iface_ext_edits(inputs: &[(&str, &CompUnit)]) -> Vec<Edits> {
    let mut out: Vec<Edits> = vec![Vec::new(); inputs.len()];
    let mut exts: Vec<(usize, &TypeDecl)> = Vec::new();
    for (fi, (src, unit)) in inputs.iter().enumerate() {
        if src.contains("extension I") {
            each_type(&unit.items, &mut |td| {
                if td.kind == TypeKind::Extension && td.constraints.is_empty() && td.bases.is_empty() && !td.members.is_empty() {
                    exts.push((fi, td));
                }
            });
        }
    }
    for (fi, ext) in exts {
        let src = inputs[fi].0;
        let mut of: Vec<(usize, usize)> = Vec::new();
        for (i, (s, unit)) in inputs.iter().enumerate() {
            if s.contains("interface ") {
                each_type(&unit.items, &mut |td| {
                    if td.kind == TypeKind::Interface
                        && td.name.text(s) == ext.name.text(src)
                        && td.generic_params.len() == ext.generic_params.len()
                    {
                        of.push((i, td.span.hi as usize));
                    }
                });
            }
        }
        // (Of several, the one of the same namespace.)
        if of.len() > 1 {
            let spaces = namespaces(&inputs[fi].1.items, ext.span);
            let best = (0..=spaces.len()).rev().find_map(|n| {
                let inside: Vec<_> = of
                    .iter()
                    .copied()
                    .filter(|&(i, hi)| i == fi && spaces[..n].iter().all(|s| s.lo as usize <= hi && hi <= s.hi as usize))
                    .collect();
                (!inside.is_empty()).then_some(inside)
            });
            of = best.unwrap_or(of);
        }
        let [(into, hi)] = of[..] else { continue };
        let Some(close) = inputs[into].0[..hi].rfind('}') else { continue };
        let lo = ext.members.iter().map(|m| member_lo(m)).min().unwrap_or(0);
        let Some(end) = src[..ext.span.hi as usize].rfind('}') else { continue };
        // (N47: nothing is between them where it is half-written.)
        let text = src.get(lo..end).unwrap_or("");
        // (On one line, so that the lines after it keep their numbers.)
        let text = if text.contains("//") { format!("\n{text}\n") } else { text.replace('\n', " ") };
        let (a, b) = (ext.span.lo as usize, ext.span.hi as usize);
        out[fi].push((a, b, "\n".repeat(src[a..b].matches('\n').count())));
        out[into].push((close, close, text));
    }
    out
}

/// Where the tokens of `text` are.
fn words(text: &str) -> Vec<newbf_lexer::Span> {
    let mut all = Vec::new();
    crate::nested_lift::tokens_with_holes(text, 0, text.len(), &mut all);
    all.into_iter().map(|t| t.span).collect()
}

/// What is written before a method copied from the interface named after it.
pub(crate) const COPIED: &str = "/*copied of ";

/// N42: `interface IParsable { static Self Read(); static Self Two() =>
/// Read(); }`: a static method with a body is each implementing type's own,
/// for `Self` and the interface's other statics are that type's. It is written
/// into those that do not say their own, and loses its body where it was if
/// that says either. (Not of generic interfaces, nor of those that another
/// user type shares the name of.)
pub(crate) fn static_default_edits(inputs: &[(&str, &CompUnit)]) -> Vec<Edits> {
    let mut out: Vec<Edits> = vec![Vec::new(); inputs.len()];
    let has = |ms: &[(Modifier, newbf_lexer::Span)], m: Modifier| ms.iter().any(|(x, _)| *x == m);
    let mut ifaces: Vec<(usize, &TypeDecl)> = Vec::new();
    for (fi, (src, unit)) in inputs.iter().enumerate() {
        if src.contains("interface ") {
            each_type(&unit.items, &mut |td| {
                if td.kind == TypeKind::Interface {
                    ifaces.push((fi, td));
                }
            });
        }
    }
    let defaults = |td: &TypeDecl| {
        td.members.iter().any(|m| matches!(m, Member::Method { modifiers, body, .. } if has(modifiers, Modifier::Static) && !matches!(body, MethodBody::None)))
    };
    // (N44: and of a plain enum, which is a number here, also the others.)
    let enums = inputs.iter().any(|(src, unit)| {
        let mut has = false;
        if src.contains("enum ") {
            each_type(&unit.items, &mut |td| has |= !td.bases.is_empty() && crate::using_fwd::is_plain_enum(td));
        }
        has
    });
    if !enums && !ifaces.iter().any(|(_, td)| td.generic_params.is_empty() && defaults(td)) {
        return out;
    }
    let named = |ty: &newbf_parser::Type, src: &str| -> Option<(usize, &TypeDecl)> {
        let newbf_parser::Type::Path { segments, .. } = ty else { return None };
        let last = segments.last()?;
        let mut of = ifaces.iter().filter(|(fi, td)| {
            td.generic_params.is_empty() && last.args.is_empty() && td.name.text(inputs[*fi].0) == last.name.text(src)
        });
        let one = of.next()?;
        of.next().is_none().then_some(*one)
    };
    let statics: std::collections::HashSet<&str> = (ifaces.iter())
        .flat_map(|(fi, td)| td.members.iter().map(move |m| (*fi, m)))
        .filter_map(|(fi, m)| match m {
            Member::Method { modifiers, name, .. } | Member::Property { modifiers, name, .. } if has(modifiers, Modifier::Static) => {
                Some(name.text(inputs[fi].0))
            }
            _ => None,
        })
        .collect();
    // The body goes where it was.
    for (fi, td) in ifaces.iter().filter(|(_, td)| td.generic_params.is_empty()) {
        let src = inputs[*fi].0;
        for m in &td.members {
            if let Member::Method { modifiers, span, name, body, .. } = m
                && has(modifiers, Modifier::Static)
                && !matches!(body, MethodBody::None)
            {
                let text = &src[span.lo as usize..span.hi as usize];
                let of_its_own = words(text).into_iter().any(|t| {
                    let w = t.text(text);
                    w == "Self" || w != name.text(src) && statics.contains(w)
                });
                if !of_its_own {
                    continue;
                }
                let (lo, hi) = match body {
                    MethodBody::Block(b) => (b.span().lo as usize, b.span().hi as usize),
                    MethodBody::Expr(e) => {
                        let Some(arrow) = src[..e.span().lo as usize].rfind("=>") else { continue };
                        (arrow, e.span().hi as usize)
                    }
                    MethodBody::None => continue,
                };
                let end = if matches!(body, MethodBody::Block(_)) { ";" } else { "" };
                out[*fi].push((lo, hi, format!("{end}{}", "\n".repeat(src[lo..hi].matches('\n').count()))));
            }
        }
    }
    for (fi, (src, unit)) in inputs.iter().enumerate() {
        each_type(&unit.items, &mut |td| {
            if !matches!(td.kind, TypeKind::Class | TypeKind::Struct | TypeKind::Enum | TypeKind::Extension) || td.bases.is_empty() {
                return;
            }
            let mut of: Vec<(usize, &TypeDecl)> = td.bases.iter().filter_map(|b| named(b, src)).collect();
            let mut i = 0;
            while i < of.len() {
                let (ifi, it) = of[i];
                for b in it.bases.iter().filter_map(|b| named(b, inputs[ifi].0)) {
                    if !of.iter().any(|(_, o)| std::ptr::eq(*o, b.1)) {
                        of.push(b);
                    }
                }
                i += 1;
            }
            let mut add = String::new();
            let mut said: Vec<(&str, usize)> = (td.members.iter())
                .filter_map(|m| match m {
                    Member::Method { name, params, .. } => Some((name.text(src), params.len())),
                    Member::Property { name, .. } => Some((name.text(src), usize::MAX)),
                    _ => None,
                })
                .collect();
            let plain = crate::using_fwd::is_plain_enum(td);
            for (ifi, it) in of {
                let isrc = inputs[ifi].0;
                let inner: Vec<&str> = (it.members.iter())
                    .filter_map(|m| match m {
                        Member::Nested(n) => Some(n.name.text(isrc)),
                        Member::TypeAlias { name, .. } => Some(name.text(isrc)),
                        _ => None,
                    })
                    .collect();
                for m in &it.members {
                    let (modifiers, span, name, count, body) = match m {
                        Member::Method { modifiers, span, name, params, body, .. } => (modifiers, span, name, params.len(), !matches!(body, MethodBody::None)),
                        Member::Property { modifiers, span, name, accessors, .. } if plain => {
                            (modifiers, span, name, usize::MAX, accessors.iter().all(|a| !matches!(a.body, MethodBody::None)))
                        }
                        _ => continue,
                    };
                    let key = (name.text(isrc), count);
                    if !plain && !has(modifiers, Modifier::Static) || !body || said.contains(&key) {
                        continue;
                    }
                    said.push(key);
                    let text = &isrc[span.lo as usize..span.hi as usize];
                    let mut edits: Edits = Vec::new();
                    for t in words(text) {
                        if inner.contains(&t.text(text)) && !text[..t.lo as usize].trim_end().ends_with('.') {
                            edits.push((t.lo as usize, t.lo as usize, format!("{}.", it.name.text(isrc))));
                        }
                    }
                    let text = crate::const_type::apply(text, edits);
                    let seen = [Modifier::Public, Modifier::Private, Modifier::Protected, Modifier::Internal].iter().any(|m| has(modifiers, *m));
                    // (N44: the checks are told whose it is.)
                    add += &format!(" {COPIED}{}*/", it.name.text(isrc));
                    add += if seen { " " } else { " public " };
                    add += &(if text.contains("//") { format!("{text}\n") } else { text.replace('\n', " ") });
                }
            }
            if !add.is_empty()
                && let Some(close) = src[..td.span.hi as usize].rfind('}')
            {
                out[fi].push((close, close, add));
            }
        });
    }
    out
}

/// The `namespace { … }` blocks around `at`, the outermost first.
fn namespaces(items: &[Item], at: newbf_lexer::Span) -> Vec<newbf_lexer::Span> {
    for it in items {
        if let Item::Namespace { span, body: Some(body), .. } = it
            && span.lo <= at.lo
            && at.hi <= span.hi
        {
            let mut v = vec![*span];
            v.extend(namespaces(body, at));
            return v;
        }
    }
    Vec::new()
}

fn member_lo(m: &Member) -> usize {
    m.span().lo as usize
}

/// The number or character type a corlib struct stands for, and the struct
/// lowering looks in for it.
fn primitive_of(name: &str) -> Option<(&'static str, &'static str)> {
    Some(match name {
        "Int8" => ("int8", "Int8"),
        "Int16" => ("int16", "Int16"),
        "Int32" => ("int32", "Int32"),
        "Int64" | "Int" => ("int64", "Int64"),
        "UInt8" => ("uint8", "UInt8"),
        "UInt16" => ("uint16", "UInt16"),
        "UInt32" => ("uint32", "UInt32"),
        "UInt64" | "UInt" => ("uint64", "UInt64"),
        "Char8" => ("char8", "Char8"),
        "Char16" => ("char16", "Char16"),
        "Char32" => ("char32", "Char32"),
        "Float" => ("float", "Float"),
        "Double" => ("double", "Double"),
        "Boolean" => ("bool", "Boolean"),
        _ => return None,
    })
}

/// `extension Int32 { public bool IsEven => this % 2 == 0; }`: the members of
/// a number are static methods that take it, as corlib's own are.
pub(crate) fn prim_ext_edits(inputs: &[(&str, &CompUnit)]) -> Vec<Edits> {
    let mut out: Vec<Edits> = vec![Vec::new(); inputs.len()];
    for (fi, (src, unit)) in inputs.iter().enumerate() {
        if !src.contains("extension ") {
            continue;
        }
        each_type(&unit.items, &mut |td| {
            if td.kind != TypeKind::Extension {
                return;
            }
            let Some((prim, holder)) = primitive_of(td.name.text(src)) else { return };
            let edits = &mut out[fi];
            if td.name.text(src) != holder {
                edits.push((td.name.lo as usize, td.name.hi as usize, holder.to_string()));
            }
            for m in &td.members {
                let fixed = |ms: &[(Modifier, newbf_lexer::Span)]| ms.iter().any(|(m, _)| matches!(m, Modifier::Static | Modifier::Mut));
                let (ty, name, bodies, more) = match m {
                    Member::Method { modifiers, return_ty, name, params, body, generic_params, .. }
                        if !fixed(modifiers) && generic_params.is_empty() =>
                    {
                        (return_ty, name, vec![body], Some(params.len()))
                    }
                    Member::Property { modifiers, ty, name, accessors, index_params, .. }
                        if !fixed(modifiers) && index_params.is_empty() && accessors.len() == 1 =>
                    {
                        (ty, name, vec![&accessors[0].body], None)
                    }
                    _ => continue,
                };
                edits.push((ty.span().lo as usize, ty.span().lo as usize, "static ".into()));
                let at = name.hi as usize;
                match more {
                    Some(n) => {
                        let Some(open) = src[at..].find('(') else { continue };
                        edits.push((at + open + 1, at + open + 1, format!("{prim} __this{}", if n > 0 { ", " } else { "" })));
                    }
                    None => {
                        edits.push((at, at, format!("({prim} __this)")));
                        // `P { get { … } }` and `P { get => e; }` lose a layer.
                        if let Member::Property { span, accessors, .. } = m
                            && src[at..].trim_start().starts_with('{')
                        {
                            let open = at + src[at..].find('{').unwrap_or(0);
                            let body = match &accessors[0].body {
                                MethodBody::Block(s) => s.span(),
                                MethodBody::Expr(e) => e.span(),
                                MethodBody::None => continue,
                            };
                            let arrow = matches!(accessors[0].body, MethodBody::Expr(_));
                            edits.push((open, body.lo as usize, if arrow { "=> ".into() } else { String::new() }));
                            edits.push((body.hi as usize, span.hi as usize, if arrow { ";".into() } else { String::new() }));
                        }
                    }
                }
                let mut this = |e: &Expr| {
                    if let Expr::This(s) = e {
                        edits.push((s.lo as usize, s.hi as usize, "__this".into()));
                    }
                    true
                };
                for b in bodies {
                    match b {
                        MethodBody::Expr(e) => walk_exprs(e, &mut this),
                        MethodBody::Block(s) => for_each_stmt_expr(s, &mut |e| walk_exprs(e, &mut this)),
                        MethodBody::None => {}
                    }
                }
            }
        });
    }
    out
}

/// N44: `Sub!(b: 3, a: 10)` is `Sub!(10, 3)`: the arguments of a mixin in the
/// order of its parameters, with the values of those left out between them.
pub(crate) fn named_mixin_edits(inputs: &[(&str, &CompUnit)]) -> Vec<Edits> {
    let mut out: Vec<Edits> = vec![Vec::new(); inputs.len()];
    // (A `name:` behind a `!(`, to begin with.)
    let may = |src: &str| src.match_indices("!(").any(|(i, _)| src[i..].lines().next().is_some_and(|l| l.contains(": ") || l.contains(":")));
    if !inputs.iter().any(|(src, _)| may(src)) {
        return out;
    }
    let mut mixins: Vec<(&str, &[newbf_parser::Param], &str)> = Vec::new();
    for (src, unit) in inputs.iter().filter(|(src, _)| src.contains("mixin ")) {
        each_type(&unit.items, &mut |td| {
            for m in &td.members {
                if let Member::Mixin { name, params, .. } = m {
                    mixins.push((name.text(src), params, src));
                }
            }
        });
    }
    for (fi, (src, unit)) in inputs.iter().enumerate().filter(|(_, (src, _))| may(src)) {
        let edits = &mut out[fi];
        let mut look = |e: &Expr| {
            let Expr::MixinCall { callee, args, .. } = e else { return true };
            let (Some(first), Some(last)) = (args.first(), args.last()) else { return true };
            if !args.iter().any(|a| matches!(a, Expr::Named { .. })) {
                return true;
            }
            let name = match &**callee {
                Expr::Ident(n) => n,
                Expr::Member { name, .. } => name,
                _ => return true,
            };
            for (_, params, of) in mixins.iter().filter(|m| m.0 == name.text(src)) {
                let mut at: Vec<Option<&str>> = vec![None; params.len()];
                let mut next = 0;
                let ok = args.iter().all(|a| {
                    let value = match a {
                        Expr::Named { name, value, .. } => {
                            let Some(k) = params.iter().position(|p| p.name.is_some_and(|n| n.text(of) == name.text(src))) else { return false };
                            next = k;
                            &**value
                        }
                        a => a,
                    };
                    next += 1;
                    at.get_mut(next - 1).is_some_and(|p| p.replace(value.span().text(src)).is_none())
                });
                let all: Option<Vec<&str>> = at.iter().zip(*params).map(|(a, p)| a.or(p.default.as_ref().map(|d| d.span().text(of)))).collect();
                if let (true, Some(all)) = (ok, all) {
                    let (lo, hi) = (first.span().lo as usize, last.span().hi as usize);
                    let lines = src[lo..hi].matches('\n').count() - all.iter().map(|a| a.matches('\n').count()).sum::<usize>().min(src[lo..hi].matches('\n').count());
                    edits.push((lo, hi, format!("{}{}", all.join(", "), "\n".repeat(lines))));
                    return false;
                }
            }
            true
        };
        each_type(&unit.items, &mut |td| {
            for m in &td.members {
                let mut of = |b: &MethodBody| match b {
                    MethodBody::Expr(e) => walk_exprs(e, &mut look),
                    MethodBody::Block(s) => for_each_stmt_expr_deep(s, &mut |e| walk_exprs(e, &mut look)),
                    MethodBody::None => {}
                };
                match m {
                    Member::Method { body, .. } | Member::Constructor { body, .. } | Member::Destructor { body, .. } | Member::Mixin { body, .. } => of(body),
                    Member::Property { accessors, .. } => accessors.iter().for_each(|a| of(&a.body)),
                    _ => {}
                }
            }
        });
    }
    out
}
