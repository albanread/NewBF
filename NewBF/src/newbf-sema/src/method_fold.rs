//! N33: method reflection answered at compile time, in the generator
//! pre-pass, inside `[Comptime]` methods. `typeof(T).GetMethod(i)`,
//! `GetMethod("Name")` and `GetMethods()` (also through a cast to
//! `TypeInstance` and through a local `let t = (TypeInstance)typeof(T);`)
//! become calls on a static helper declared in the calling type, which
//! builds the list of `T`'s declared methods (name, explicit parameter
//! count, static) as `ComptimeMethodInfo` records (ComptimeInfo.bf).
//! `GetMethod(i)` gives `Result<ComptimeMethodInfo, MethodError>`: `.Ok`
//! for an index in range, `.Err(.NoResults)` past the end.
//!
//! **Decided:** fold, as `GetFields` (N32) and `GetCustomAttribute` (N31)
//! do: NewBF emits a run-time method table only for `[Reflect(.Methods)]`
//! classes, while upstream's comptime sees every type's methods. The type
//! is known where the call is written. Outside a `[Comptime]` method, and
//! for a type marked `[Reflect]` (which has the run-time table), the
//! run-time `Type.GetMethod` stays. Constructors, operators and
//! destructors are not listed (upstream lists its constructor too; a
//! generator that counts them sees fewer).

use newbf_parser::{Attribute, Expr, Item, Member, MethodBody, TypeDecl, Type as AstType};

use crate::using_fwd::{UsingIndex, join};

pub(crate) fn method_edits(items: &[Item], src: &str, fi: usize, ix: &UsingIndex) -> Vec<(usize, usize, String)> {
    let mut out = Vec::new();
    if !src.contains("GetMethod") || !src.contains("Comptime") {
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

fn is_comptime(attrs: &[Attribute], src: &str) -> bool {
    attrs.iter().any(|a| match &a.name {
        AstType::Path { segments, .. } => segments.last().is_some_and(|s| s.name.text(src) == "Comptime"),
        _ => false,
    })
}

/// The type a receiver names: `typeof(T)`, `(TypeInstance)typeof(T)`
/// (parenthesized or not), or a local (`\u{1}name`, looked up later).
fn recv_type(e: &Expr, src: &str) -> Option<String> {
    match e {
        Expr::TypeOf { ty, .. } => Some(ty.span().text(src).to_string()),
        Expr::Paren { inner, .. } => recv_type(inner, src),
        Expr::Cast { ty, operand, .. } if matches!(ty.span().text(src).trim(), "TypeInstance" | "Type") => {
            recv_type(operand, src)
        }
        Expr::Ident(n) => Some(format!("\u{1}{}", n.text(src))),
        _ => None,
    }
}

/// `let NAME = typeof(T);` / `var` / `Type` / `TypeInstance` locals, also
/// with a `(TypeInstance)` cast before the `typeof`: name to the type text.
fn typeof_locals(body: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = body;
    while let Some(i) = rest.find("typeof(") {
        let mut before = rest[..i].trim_end();
        let after = &rest[i + 7..];
        rest = after;
        for cast in ["(TypeInstance)", "(Type)"] {
            if let Some(b) = before.strip_suffix(cast) {
                before = b.trim_end();
            }
        }
        let Some(before) = before.strip_suffix('=') else { continue };
        let before = before.trim_end();
        let name: String = before
            .chars()
            .rev()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        let kw = before[..before.len() - name.len()].trim_end();
        if name.is_empty() || !(kw.ends_with("let") || kw.ends_with("var") || kw.ends_with("Type") || kw.ends_with("TypeInstance")) {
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

enum Want {
    /// `GetMethod(i)`: the argument text.
    Index(String),
    /// `GetMethod("Name")`: the argument text.
    Named(String),
    /// `GetMethods()`.
    All,
}

fn type_edits(td: &TypeDecl, src: &str, fi: usize, prefix: &str, ix: &UsingIndex, out: &mut Vec<(usize, usize, String)>) {
    let path = join(prefix, td.name.text(src));
    let close = td.span.hi as usize;
    if close == 0 || src.as_bytes().get(close - 1) != Some(&b'}') {
        return;
    }
    let mut helpers = String::new();
    for m in &td.members {
        let (attributes, body) = match m {
            Member::Method { attributes, body, .. } => (attributes, body),
            Member::Nested(inner) => {
                type_edits(inner, src, fi, &path, ix, out);
                continue;
            }
            _ => continue,
        };
        if !is_comptime(attributes, src) {
            continue;
        }
        let mut found: Vec<(u32, u32, String, Want)> = Vec::new();
        let mut f = |x: &Expr| -> bool {
            if let Expr::Call { span, callee, args, .. } = x
                && let Expr::Member { base: recv, name, conditional: false, .. } = &**callee
                && matches!(name.text(src), "GetMethod" | "GetMethods")
                && let Some(rt) = recv_type(recv, src)
            {
                let want = match (name.text(src), args.as_slice()) {
                    ("GetMethods", []) => Some(Want::All),
                    ("GetMethod", [a @ Expr::Str(_)]) => Some(Want::Named(a.span().text(src).to_string())),
                    ("GetMethod", [a]) => Some(Want::Index(a.span().text(src).to_string())),
                    _ => None,
                };
                if let Some(w) = want {
                    found.push((span.lo, span.hi, rt, w));
                    return false;
                }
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
        if found.is_empty() {
            continue;
        }
        let locals = typeof_locals(sp.text(src));
        for (lo, hi, recv, want) in found {
            let tyt = match recv.strip_prefix('\u{1}') {
                Some(local) => match locals.iter().rev().find(|(n, _)| n == local) {
                    Some((_, t)) => t.clone(),
                    None => continue,
                },
                None => recv,
            };
            let key = if tyt.trim() == "Self" { Some(path.clone()) } else { ix.resolve(&path, &tyt) };
            let Some(key) = key else { continue };
            let Some(info) = ix.info(&key) else { continue };
            // A `[Reflect]` type has NewBF's run-time method table, which
            // comptime code reads as before (`MethodInfo m = …GetMethod(0)`).
            if info.attrs.iter().any(|a| a.name == "Reflect" || a.name == "ReflectAttribute") {
                continue;
            }
            let helper = format!("__newbf_methods_{fi}_{lo}");
            let mut adds = String::new();
            for (n, pc, st) in &info.methods {
                adds.push_str(&format!("__l.Add(ComptimeMethodInfo(\"{n}\", {pc}, {st}, typeof({tyt}))); "));
            }
            helpers.push_str(&format!(
                " static List<ComptimeMethodInfo> {helper}() {{ let __l = new List<ComptimeMethodInfo>(); {adds}return __l; }}"
            ));
            let call = match want {
                Want::All => format!("{helper}()"),
                Want::Index(a) => format!("ComptimeMethodInfo.At({helper}(), {a})"),
                Want::Named(a) => format!("ComptimeMethodInfo.Named({helper}(), {a})"),
            };
            // Keep the line count (diagnostics after the call keep their lines).
            let nl = "\n".repeat(src[lo as usize..hi as usize].matches('\n').count());
            out.push((lo as usize, hi as usize, format!("{call}{nl}")));
        }
    }
    if !helpers.is_empty() {
        out.push((close - 1, close - 1, format!("{helpers} ")));
    }
}
