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
use crate::lower::{for_each_stmt_expr, walk_exprs};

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
        let text = &src[lo..end];
        // (On one line, so that the lines after it keep their numbers.)
        let text = if text.contains("//") { format!("\n{text}\n") } else { text.replace('\n', " ") };
        let (a, b) = (ext.span.lo as usize, ext.span.hi as usize);
        out[fi].push((a, b, "\n".repeat(src[a..b].matches('\n').count())));
        out[into].push((close, close, text));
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
