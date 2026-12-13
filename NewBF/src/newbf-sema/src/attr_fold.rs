//! N31: custom attributes answered at compile time, in the generator
//! pre-pass. `typeof(T).GetCustomAttribute<A>()` (also through a local
//! `let t = typeof(T);`, and `typeof(Self)`) becomes a call of a static helper
//! declared in the calling type, which builds the attribute written on `T`
//! (its constructor arguments, then its named members) and returns
//! `Result<A>.Ok(attribute)`, or `.Err` when `T` carries none.
//! `HasCustomAttribute<A>()` becomes `true` or `false`.
//!
//! **Decided:** NewBF emits run-time attribute data only for classes marked
//! `[Reflect]`, and an attribute of a value type is built by `Invoke` in
//! upstream; the types these calls name are known where they are written, so
//! the answer is folded there.
//!
//! N42: of a receiver that is not a `typeof` (or a local holding one) the
//! helper asks at run time: `field.GetCustomAttribute<A>()` of a `FieldInfo`,
//! a `MethodInfo` or a `Type` goes through every place of the program that
//! carries an `A`. (Not those of a generic type.)

use newbf_parser::{Expr, Item, Member, MethodBody, TypeDecl};

use crate::using_fwd::{UsingIndex, join};

pub(crate) fn attr_edits(items: &[Item], src: &str, fi: usize, ix: &UsingIndex) -> Vec<(usize, usize, String)> {
    let mut out = Vec::new();
    if !src.contains("CustomAttribute<") {
        return out;
    }
    walk_items(items, src, fi, "", ix, &mut out);
    out
}

fn walk_items(items: &[Item], src: &str, fi: usize, prefix: &str, ix: &UsingIndex, out: &mut Vec<(usize, usize, String)>) {
    for it in items {
        match it {
            Item::Namespace { body: Some(body), .. } => walk_items(body, src, fi, prefix, ix, out),
            Item::Type(td) => type_edits(td, src, fi, prefix, ix, out),
            _ => {}
        }
    }
}

/// `let NAME = typeof(T);` / `var` / `Type` locals in a body's text: name to
/// the type text.
fn typeof_locals(body: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = body;
    while let Some(i) = rest.find("typeof(") {
        let before = rest[..i].trim_end();
        let after = &rest[i + 7..];
        rest = after;
        let Some(before) = before.strip_suffix('=') else { continue };
        let before = before.trim_end();
        let name: String = before.chars().rev().take_while(|c| c.is_alphanumeric() || *c == '_').collect::<Vec<_>>().into_iter().rev().collect();
        let kw = before[..before.len() - name.len()].trim_end();
        if name.is_empty() || !(kw.ends_with("let") || kw.ends_with("var") || kw.ends_with("Type")) {
            continue;
        }
        let Some(close) = after.find(')') else { continue };
        let ty = after[..close].trim();
        if ty.contains('(') {
            continue;
        }
        out.push((name, ty.to_string()));
    }
    out
}

fn type_edits(td: &TypeDecl, src: &str, fi: usize, prefix: &str, ix: &UsingIndex, out: &mut Vec<(usize, usize, String)>) {
    let path = join(prefix, td.name.text(src));
    let close = td.span.hi as usize;
    if close == 0 || src.as_bytes().get(close - 1) != Some(&b'}') {
        return;
    }
    let mut helpers = String::new();
    for m in &td.members {
        let body = match m {
            Member::Method { body, .. } | Member::Constructor { body, .. } => body,
            Member::Nested(inner) => {
                type_edits(inner, src, fi, &path, ix, out);
                continue;
            }
            _ => continue,
        };
        let (bspan, found) = {
            let mut found: Vec<(u32, u32, String, String, bool)> = Vec::new();
            let mut f = |x: &Expr| -> bool {
                if let Expr::Call { span, callee, args, .. } = x
                    && args.is_empty()
                    && let Expr::Generic { base: gb, args: gargs, .. } = &**callee
                    && let Expr::Member { base: recv, name, conditional: false, .. } = &**gb
                    && let [aty] = gargs.as_slice()
                    && matches!(name.text(src), "GetCustomAttribute" | "HasCustomAttribute")
                {
                    let recv_ty = match &**recv {
                        Expr::TypeOf { ty, .. } => Some(ty.span().text(src).to_string()),
                        Expr::Ident(n) => Some(format!("\u{1}{}", n.text(src))),
                        e => Some(format!("\u{2}{}", e.span().text(src))),
                    };
                    if let Some(rt) = recv_ty {
                        found.push((span.lo, span.hi, rt, aty.span().text(src).to_string(), name.text(src) == "HasCustomAttribute"));
                    }
                    return false;
                }
                true
            };
            let sp = match body {
                MethodBody::Block(b) => {
                    crate::lower::for_each_stmt_expr(b, &mut |x| crate::lower::walk_exprs(x, &mut f));
                    b.span()
                }
                MethodBody::Expr(e) => {
                    crate::lower::walk_exprs(e, &mut f);
                    e.span()
                }
                MethodBody::None => continue,
            };
            (sp, found)
        };
        if found.is_empty() {
            continue;
        }
        let locals = typeof_locals(bspan.text(src));
        for (lo, hi, recv, aty, is_has) in found {
            let known = match (recv.strip_prefix('\u{1}'), recv.strip_prefix('\u{2}')) {
                (Some(local), _) => locals.iter().rev().find(|(n, _)| n == local).map(|(_, t)| t.clone()),
                (_, Some(_)) => None,
                _ => Some(recv.clone()),
            };
            let Some(tyt) = known else {
                let helper = format!("__newbf_attr_{fi}_{lo}");
                let want = aty.rsplit('.').next().unwrap_or(&aty).trim();
                let new = if ix.resolve(&path, &aty).is_some_and(|k| ix.is_class(&k)) { "new " } else { "" };
                let (ret, none) = if is_has { ("bool".to_string(), "false") } else { (format!("Result<{aty}>"), ".Err") };
                let mut of = [String::new(), String::new(), String::new()];
                for (ty, member, a) in ix.carriers(want) {
                    let i = member.map_or(0, |(m, _)| 1 + m as usize);
                    let name = member.map_or(String::new(), |(_, n)| format!(" && __n == \"{n}\""));
                    let body = if is_has {
                        "return true;".to_string()
                    } else {
                        let named: String = a.named.iter().map(|(n, v)| format!("__a.{n} = {v}; ")).collect();
                        format!("var __a = {new}{aty}({}); {named}return .Ok(__a);", a.pos.join(", "))
                    };
                    of[i].push_str(&format!(" if (__t == typeof({ty}){name}) {{ {body} }}"));
                }
                let [types, fields, methods] = of;
                helpers.push_str(&format!(" static {ret} {helper}(Type __t) {{{types} return {none}; }}"));
                for (of, checks) in [("FieldInfo", fields), ("MethodInfo", methods)] {
                    if checks.is_empty() && !src.contains(if of == "FieldInfo" { "GetField" } else { "GetMethod" }) {
                        continue;
                    }
                    helpers.push_str(&format!(
                        " static {ret} {helper}({of} __m) {{ Type __t = __m.DeclaringType; StringView __n = __m.Name;{checks} return {none}; }}"
                    ));
                }
                let recv_hi = lo as usize + recv.len() - 1;
                out.push((lo as usize, lo as usize, format!("{helper}(")));
                out.push((recv_hi, hi as usize, ")".to_string()));
                continue;
            };
            let key = if tyt.trim() == "Self" { Some(path.clone()) } else { ix.resolve(&path, &tyt) };
            let Some(key) = key else { continue };
            let Some(info) = ix.info(&key) else { continue };
            let want = aty.rsplit('.').next().unwrap_or(&aty).trim().to_string();
            let attr = info.attrs.iter().find(|a| a.name == want || format!("{}Attribute", a.name) == want);
            if is_has {
                out.push((lo as usize, hi as usize, if attr.is_some() { "true" } else { "false" }.to_string()));
                continue;
            }
            let helper = format!("__newbf_attr_{fi}_{lo}");
            let body = match attr {
                None => "return .Err;".to_string(),
                Some(a) => {
                    let akey = ix.resolve(&path, &aty);
                    let new = if akey.as_deref().is_some_and(|k| ix.is_class(k)) { "new " } else { "" };
                    let mut b = format!("var __a = {new}{aty}({}); ", a.pos.join(", "));
                    for (n, v) in &a.named {
                        b.push_str(&format!("__a.{n} = {v}; "));
                    }
                    b.push_str("return .Ok(__a);");
                    b
                }
            };
            helpers.push_str(&format!(" static Result<{aty}> {helper}() {{ {body} }}"));
            out.push((lo as usize, hi as usize, format!("{helper}()")));
        }
    }
    if !helpers.is_empty() {
        out.push((close - 1, close - 1, format!("{helpers} ")));
    }
}
