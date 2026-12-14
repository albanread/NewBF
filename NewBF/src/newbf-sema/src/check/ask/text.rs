//! A declaration as one would write it, with its type arguments in place, its
//! comment, and what it belongs to.

use newbf_parser::{Expr, GenericParam, Member, Modifier, Param, Type, TypeDecl, TypeKind, WhereClause};

use super::{At, Told};
use crate::check::infer::bind_to;
use crate::check::ty::{DeclKind, Index, Mem, Place, Ty, has, modifiers};

/// A text on one line, with one blank where there were many.
pub(super) fn squeezed(t: &str) -> String {
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The `this` of a constructor.
pub(super) fn this_of(at: At, src: &str) -> At {
    let text = &src[at.lo as usize..at.hi as usize];
    let lo = at.lo + text.find("this").unwrap_or(0) as u32;
    At { lo, hi: (lo + 4).min(at.hi.max(lo)), ..at }
}

/// The `///` lines or the `/** … */` before the byte `lo` of `src`, without
/// what marks them.
pub(super) fn comment_before(src: &str, lo: u32) -> String {
    let mut before = src[..lo as usize].trim_end();
    let mut lines: Vec<&str> = Vec::new();
    if before.ends_with("*/") && let Some(i) = before.rfind("/*") {
        let text = &before[i..];
        let Some(inner) = text.strip_prefix("/**").and_then(|t| t.strip_suffix("*/")).filter(|t| !t.starts_with('/')) else { return String::new() };
        lines = inner.lines().map(|l| l.trim().trim_start_matches('*').trim()).collect();
    } else {
        loop {
            let from = before.rfind('\n').map_or(0, |i| i + 1);
            let Some(t) = before[from..].trim().strip_prefix("///").filter(|t| !t.starts_with('/')) else { break };
            lines.insert(0, t.strip_prefix(' ').unwrap_or(t).trim_end());
            before = before[..from].trim_end();
        }
    }
    while lines.first().is_some_and(|l| l.is_empty()) {
        lines.remove(0);
    }
    while lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    lines.join("\n")
}

impl<'a> Index<'a> {
    /// The type `t` of `at`, with what its names stand for; as it is written
    /// where it is not known.
    pub(super) fn type_text(&self, t: &'a Type, at: &Place<'a>, map: &[(&'a str, Ty)]) -> String {
        let ty = self.ty(t, at).subst(map);
        if ty.is_open() { squeezed(t.span().text(self.src(at.file))) } else { self.show(&ty) }
    }

    pub(super) fn param_text(&self, p: &'a Param, at: &Place<'a>, map: &[(&'a str, Ty)]) -> String {
        let src = self.src(at.file);
        let mut out = String::new();
        if let Some((m, _)) = p.modifier {
            out += m.as_str();
            out.push(' ');
        }
        out += &self.type_text(&p.ty, at, map);
        if let Some(n) = p.name {
            out.push(' ');
            out += n.text(src);
        }
        if let Some(d) = &p.default {
            out += " = ";
            out += &squeezed(d.span().text(src));
        }
        out
    }

    /// `(int a, String b)`
    pub(super) fn params_text(&self, params: &'a [Param], at: &Place<'a>, map: &[(&'a str, Ty)]) -> String {
        params.iter().map(|p| self.param_text(p, at, map)).collect::<Vec<_>>().join(", ")
    }

    fn generics_text(&self, gps: &'a [GenericParam], src: &str, map: &[(&'a str, Ty)]) -> String {
        if gps.is_empty() {
            return String::new();
        }
        let one = |g: &GenericParam| {
            let n = g.name.text(src);
            map.iter().find(|(m, t)| *m == n && !t.is_open()).map_or_else(|| n.to_string(), |(_, t)| self.show(t))
        };
        format!("<{}>", gps.iter().map(one).collect::<Vec<_>>().join(", "))
    }

    fn where_text(&self, all: &'a [WhereClause], src: &str, map: &[(&'a str, Ty)]) -> String {
        let open = |w: &&WhereClause| !map.iter().any(|(m, t)| *m == w.name.text(src) && !t.is_open() && !matches!(t, Ty::Param(_)));
        all.iter().filter(open).map(|w| format!(" {}", squeezed(w.span.text(src).trim_end_matches(['{', ';'])))).collect()
    }

    fn mods_text(&self, mods: &[(Modifier, newbf_lexer::Span)]) -> String {
        mods.iter().map(|(m, _)| format!("{} ", m.as_str())).collect()
    }

    /// The name of the type `id` with `args`, and all that it stands in.
    pub(super) fn whole_name(&self, id: usize, args: &[Ty]) -> String {
        let d = &self.decls[id];
        if d.name.starts_with('{') {
            return if d.ns.is_empty() { "the program".into() } else { d.ns.to_string() };
        }
        let name = self.show(&Ty::Named(id, args.into()));
        if d.ns.is_empty() { name } else { format!("{}.{name}", d.ns) }
    }

    /// `m`, with what is known of its type arguments.
    pub(super) fn told_member(&self, m: &Mem<'a>) -> Told {
        let src = self.src(m.part.file);
        let mut at = self.place_in(m.owner, m.part);
        let map = &m.map[..];
        let mods = self.mods_text(modifiers(m.m));
        let text = match m.m {
            Member::Field { ty, name, init, is_event, .. } => {
                let mut t = format!("{mods}{}{} {}", if *is_event { "event " } else { "" }, self.type_text(ty, &at, map), name.text(src));
                // (The value of a constant is what one wants to know.)
                if has(modifiers(m.m), Modifier::Const)
                    && let Some(e) = init
                {
                    t += &format!(" = {}", shortened(e, src));
                }
                t
            }
            Member::Property { ty, name, accessors, index_params, .. } => {
                let index = if index_params.is_empty() { String::new() } else { format!("[{}]", self.params_text(index_params, &at, map)) };
                let all: String = accessors.iter().map(|a| format!("{}{}; ", self.mods_text(&a.modifiers), a.kind.as_str())).collect();
                let all = if accessors.is_empty() { "get; ".to_string() } else { all };
                format!("{mods}{} {}{index} {{ {all}}}", self.type_text(ty, &at, map), name.text(src))
            }
            Member::Method { return_ty, name, generic_params, params, constraints, .. } => {
                at.gps.extend(generic_params.iter().map(|g| g.name.text(src)));
                let name = squeezed(name.text(src));
                // (`static operator String(int a)` names its type last.)
                let given = if name.starts_with("operator") && return_ty.span().lo > m.m.span().lo && matches!(return_ty, Type::Var(_)) { String::new() } else { format!("{} ", self.type_text(return_ty, &at, map)) };
                format!(
                    "{mods}{given}{name}{}({}){}",
                    self.generics_text(generic_params, src, map),
                    self.params_text(params, &at, map),
                    self.where_text(constraints, src, map)
                )
            }
            Member::Mixin { name, generic_params, params, constraints, .. } => {
                at.gps.extend(generic_params.iter().map(|g| g.name.text(src)));
                format!(
                    "{}mixin {}{}({}){}",
                    mods.replace("mixin ", ""),
                    name.text(src),
                    self.generics_text(generic_params, src, map),
                    self.params_text(params, &at, map),
                    self.where_text(constraints, src, map)
                )
            }
            Member::Constructor { generic_params, params, .. } => {
                at.gps.extend(generic_params.iter().map(|g| g.name.text(src)));
                format!("{mods}this({})", self.params_text(params, &at, map))
            }
            Member::EnumCase { name, payload, .. } => {
                let n = name.text(src);
                let values = if payload.is_empty() { String::new() } else { format!("({})", self.params_text(payload, &at, map)) };
                let number = if payload.is_empty() && !self.has_payload(m.owner) { self.case_number(Some(m.owner), n, 0) } else { None };
                format!("case {n}{values}{}", number.map_or(String::new(), |k| format!(" = {k}")))
            }
            _ => squeezed(m.m.span().text(src).lines().next().unwrap_or("")),
        };
        let args: Vec<Ty> = self.decls[m.owner].gps.iter().map(|g| Ty::Param((*g).into()).subst(map)).collect();
        let name = super::named_member(m.m).and_then(|(s, _)| self.at_of(m.part.file, s.text(src)));
        Told { text, of: self.whole_name(m.owner, &args), comment: comment_before(src, m.m.span().lo), at: name, ..Told::default() }
    }

    /// The type `id` with `args`.
    pub(super) fn told_type(&self, id: usize, args: &[Ty]) -> Told {
        let d = &self.decls[id];
        let src = self.src(d.file);
        let map: Vec<(&'a str, Ty)> = d.gps.iter().copied().zip(args.iter().cloned()).collect();
        let at = Place { gps: d.gps.clone(), decl: d.outer, ..self.place_of(id) };
        let named = |n: &str| {
            if d.gps.is_empty() {
                return n.to_string();
            }
            let one = |g: &&str| map.iter().find(|(m, t)| m == g && !t.is_open()).map_or_else(|| g.to_string(), |(_, t)| self.show(t));
            format!("{n}<{}>", d.gps.iter().map(one).collect::<Vec<_>>().join(", "))
        };
        let declared = self.at_decl(id);
        let start = self.declared_from(id);
        let text = match &d.kind {
            DeclKind::Type(td) => self.head_of(td, &named(d.name), &at, &map, src),
            DeclKind::Delegate { dlg, ret, params } => {
                let word = if *dlg { "delegate" } else { "function" };
                format!("{word} {} {}({})", self.type_text(ret, &at, &map), named(d.name), self.params_text(params, &at, &map))
            }
            DeclKind::Alias(t) => format!("typealias {} = {}", named(d.name), self.type_text(t, &at, &map)),
        };
        let of = match d.outer.filter(|o| !self.decls[*o].name.starts_with('{')) {
            Some(o) => self.whole_name(o, &self.decls[o].gps.iter().map(|g| Ty::Param((*g).into())).collect::<Vec<_>>()),
            None => d.ns.to_string(),
        };
        Told { text, of, comment: start.map_or(String::new(), |lo| comment_before(src, lo)), at: declared, ..Told::default() }
    }

    /// Where the declaration of `id` begins, with its attributes.
    fn declared_from(&self, id: usize) -> Option<u32> {
        let d = &self.decls[id];
        if let Some(td) = d.td() {
            return Some(td.span.lo);
        }
        // (A delegate or an alias: the statement that its name is in.)
        let at = self.at_decl(id)?;
        let src = self.src(d.file);
        let from = src[..at.lo as usize].rfind(['\n', ';', '{', '}']).map_or(0, |i| i + 1);
        Some((from + src[from..].len() - src[from..].trim_start().len()) as u32)
    }

    fn head_of(&self, td: &'a TypeDecl, name: &str, at: &Place<'a>, map: &[(&'a str, Ty)], src: &str) -> String {
        let mut out = self.mods_text(&td.modifiers);
        out += td.kind.as_str();
        out.push(' ');
        out += name;
        if !td.bases.is_empty() {
            out += " : ";
            out += &td.bases.iter().map(|b| self.type_text(b, at, map)).collect::<Vec<_>>().join(", ");
        }
        if td.kind != TypeKind::Enum {
            out += &self.where_text(&td.constraints, src, map);
        }
        out
    }

    pub(super) fn told_type_param(&self, n: &str, at: &Place<'a>, declared: Option<At>) -> Told {
        // What is asked of it, where it is declared.
        let asked = self.chain(at.decl).find_map(|i| {
            self.decls[i].parts.iter().find_map(|p| {
                let src = self.src(p.file);
                p.td.constraints.iter().find(|w| w.name.text(src) == n).map(|w| squeezed(w.span.text(src).trim_end_matches(['{', ';'])))
            })
        });
        let text = match asked.filter(|_| !at.gps.contains(&n) || declared.is_none()) {
            Some(w) => format!("{n} {w}"),
            None => n.to_string(),
        };
        Told { text, of: "a type parameter".into(), at: declared, ..Told::default() }
    }

    /// A method in a method, up to what it does.
    pub(super) fn head_of_inner(&self, at: At, name: &str) -> String {
        let src = self.src(at.file as usize);
        let from = src[..at.lo as usize].rfind(['\n', ';', '{', '}']).map_or(0, |i| i + 1);
        let rest = &src[at.lo as usize..];
        let mut deep = 0;
        let end = rest.find(|c: char| {
            deep += i32::from(c == '(') - i32::from(c == ')');
            c == ')' && deep == 0
        });
        end.map_or(name.to_string(), |n| squeezed(&src[from..at.lo as usize + n + 1]))
    }

    /// What `p`, the first parameter of an extension method, says of the type
    /// parameters `gps`, where a `t` is before its name.
    pub(super) fn bound_by(&self, p: &Ty, t: &Ty, gps: &[&'a str]) -> Vec<(&'a str, Ty)> {
        let mut out = Vec::new();
        bind_to(p, t, gps, &mut out);
        out
    }
}

fn shortened(e: &Expr, src: &str) -> String {
    let t = squeezed(e.span().text(src));
    if t.chars().count() > 60 { format!("{}…", t.chars().take(60).collect::<String>()) } else { t }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_comment_of_a_declaration() {
        let src = "// none\n/// One.\n///  Two.\nint a;\n\n/** Of b.\n * More.\n */\nint b;\n/* no */ int c; // x\n//// rule\nint d;";
        let of = |w: &str| comment_before(src, src.find(w).unwrap() as u32);
        assert_eq!(of("int a"), "One.\n Two.");
        assert_eq!(of("int b"), "Of b.\nMore.");
        assert_eq!(of("int c"), "");
        assert_eq!(of("int d"), "");
    }
}
