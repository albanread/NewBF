//! What a file declares, one in another.

use newbf_parser::{Item, Member, Stmt, Type, TypeDecl, TypeKind};

use super::{Text, What, named_member, text::squeezed};

/// A declaration of a file.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Symbol {
    pub name: String,
    pub detail: String,
    pub what: What,
    /// All of it, and its name.
    pub lo: u32,
    pub hi: u32,
    pub name_lo: u32,
    pub name_hi: u32,
    pub inner: Vec<Symbol>,
}

/// All that `t` declares.
pub fn outline(t: &Text) -> Vec<Symbol> {
    items(&t.unit.items, &t.src)
}

fn symbol(name: &str, detail: String, what: What, span: newbf_lexer::Span, at: newbf_lexer::Span, inner: Vec<Symbol>) -> Symbol {
    // (A name is within what it names, whatever could not be read.)
    let lo = span.lo.min(at.lo);
    let hi = inner.iter().map(|s| s.hi).fold(span.hi.max(at.hi), u32::max);
    Symbol { name: squeezed(name), detail, what, lo, hi, name_lo: at.lo, name_hi: at.hi, inner }
}

fn items(all: &[Item], src: &str) -> Vec<Symbol> {
    let mut out: Vec<Symbol> = Vec::new();
    for (k, it) in all.iter().enumerate() {
        let one = match it {
            Item::Namespace { path, body, span, .. } => match body {
                Some(b) => symbol(path.span().text(src), String::new(), What::Namespace, *span, path.span(), items(b, src)),
                // `namespace A;` has the rest of the file.
                None => {
                    let inner = items(&all[k + 1..], src);
                    out.push(symbol(path.span().text(src), String::new(), What::Namespace, *span, path.span(), inner));
                    return out;
                }
            },
            Item::Type(td) => of_type(td, src),
            Item::Delegate { span, name, return_ty, params, .. } => {
                symbol(name.text(src), shape(Some(return_ty), params, src), What::Delegate, *span, *name, Vec::new())
            }
            Item::TypeAlias { span, name, target, .. } => symbol(name.text(src), squeezed(target.span().text(src)), What::Alias, *span, *name, Vec::new()),
            Item::Using { .. } | Item::Error(_) => continue,
        };
        if !one.name.is_empty() {
            out.push(one);
        }
    }
    out
}

fn shape(ret: Option<&Type>, params: &[newbf_parser::Param], src: &str) -> String {
    let all: Vec<String> = params.iter().map(|p| squeezed(p.ty.span().text(src))).collect();
    let ret = ret.map_or(String::new(), |t| format!("{} ", squeezed(t.span().text(src))));
    format!("{ret}({})", all.join(", "))
}

fn of_type(td: &TypeDecl, src: &str) -> Symbol {
    let what = match td.kind {
        TypeKind::Class | TypeKind::Extension => What::Class,
        TypeKind::Struct => What::Struct,
        TypeKind::Enum => What::Enum,
        TypeKind::Interface => What::Interface,
    };
    let name = td.name.text(src);
    let name = if name.starts_with('{') { "static" } else { name };
    let detail = if td.kind == TypeKind::Extension { "extension".to_string() } else { String::new() };
    let inner = td.members.iter().filter_map(|m| of_member(m, src)).collect();
    symbol(name, detail, what, td.span, td.name, inner)
}

fn of_member(m: &Member, src: &str) -> Option<Symbol> {
    if let Member::Nested(td) = m {
        return Some(of_type(td, src));
    }
    if let Member::Destructor { span, .. } = m {
        let hi = span.text(src).find('(').map_or(span.hi, |i| span.lo + i as u32);
        return Some(symbol("~this", String::new(), What::Constructor, *span, newbf_lexer::Span { hi, ..*span }, Vec::new()));
    }
    let (name, what) = named_member(m)?;
    let detail = match m {
        Member::Field { ty, .. } | Member::Property { ty, .. } => squeezed(ty.span().text(src)),
        Member::Method { return_ty, params, .. } => shape(Some(return_ty), params, src),
        Member::Constructor { params, .. } | Member::Mixin { params, .. } => shape(None, params, src),
        Member::EnumCase { payload, .. } if !payload.is_empty() => shape(None, payload, src),
        Member::TypeAlias { target, .. } => squeezed(target.span().text(src)),
        _ => String::new(),
    };
    if what == What::Constructor {
        // (`int P { get; } = 1;` is set by a block that has no name.)
        if crate::lower::is_init_block(m.span(), src) {
            return None;
        }
        let at = super::text::this_of(super::At { file: 0, lo: name.lo, hi: name.hi }, src);
        let at = newbf_lexer::Span { lo: at.lo, hi: at.hi, ..name };
        return Some(symbol("this", detail, what, m.span(), at, Vec::new()));
    }
    let body = match m {
        Member::Method { body: newbf_parser::MethodBody::Block(b), .. } => inner(b, src),
        _ => Vec::new(),
    };
    Some(symbol(name.text(src), detail, what, m.span(), name, body)).filter(|s| !s.name.is_empty())
}

/// The methods in a method.
fn inner(b: &Stmt, src: &str) -> Vec<Symbol> {
    let Stmt::Block { stmts, .. } = b else { return Vec::new() };
    let of = |s: &Stmt| match s {
        Stmt::LocalFunction { span, name, return_ty, params, .. } => Some(symbol(name.text(src), shape(Some(return_ty), params, src), What::Inner, *span, *name, Vec::new())),
        Stmt::MixinDecl { span, name, params, .. } => Some(symbol(name.text(src), shape(None, params, src), What::Inner, *span, *name, Vec::new())),
        _ => None,
    };
    stmts.iter().filter_map(of).filter(|s| !s.name.is_empty()).collect()
}
