//! N47: `[StaticHook]`, upstream's attribute that puts `function` fields
//! before the static methods of a type, so that a program may change them.
//! There the attribute writes the code while the program is compiled, with
//! what `GetMethods` tells of each method; here a source pre-pass writes the
//! same from the declarations:
//!
//! - `[StaticHook(typeof(S))] struct Hook {}` gets, for each static method `M`
//!   of `S` that is marked `[StaticHook]`, a field `sM` and an `M` that calls
//!   the field where it is set, and `S.M` where it is not;
//! - `[StaticHook(typeof(H), typeof(D))] struct Mine {}`, where `H` is such a
//!   `Hook`, puts the marked methods of `D` into the fields of `H` before
//!   `Main` runs, and has fields of the same names with what was there.

use newbf_parser::{Attribute, CompUnit, Expr, Item, Member, Modifier, ParamModifier, TypeDecl};

type Edits = Vec<(usize, usize, String)>;

/// A type, with the names of those it is in, and where it is.
struct At<'a> {
    path: Vec<&'a str>,
    td: &'a TypeDecl,
    file: usize,
}

fn hook_of<'a>(attrs: &'a [Attribute], src: &str) -> Option<&'a Attribute> {
    attrs.iter().find(|a| {
        let t = a.name.span().text(src);
        matches!(t.rsplit('.').next().unwrap_or(t).trim(), "StaticHook" | "StaticHookAttribute")
    })
}

/// The types that the attribute names.
fn named<'a>(a: &'a Attribute, src: &'a str) -> Vec<&'a str> {
    a.args.iter().filter_map(|e| if let Expr::TypeOf { ty, .. } = e { Some(ty.span().text(src).trim()) } else { None }).collect()
}

fn gather<'a>(td: &'a TypeDecl, src: &'a str, file: usize, path: &[&'a str], out: &mut Vec<At<'a>>) {
    let mut path = path.to_vec();
    path.push(td.name.text(src));
    for m in &td.members {
        if let Member::Nested(n) = m {
            gather(n, src, file, &path, out);
        }
    }
    out.push(At { path, td, file });
}

fn tops<'a>(items: &'a [Item], f: &mut dyn FnMut(&'a TypeDecl)) {
    for it in items {
        match it {
            Item::Namespace { body: Some(body), .. } => tops(body, f),
            Item::Type(td) => f(td),
            _ => {}
        }
    }
}

/// The type `name` written in `from`: the nearest whose path ends so.
fn find<'t, 'a>(all: &'t [At<'a>], from: &At<'a>, name: &str) -> Option<&'t At<'a>> {
    if name == "SelfOuter" {
        return all.iter().find(|a| a.file == from.file && a.path[..] == from.path[..from.path.len() - 1]);
    }
    let want: Vec<&str> = name.split('.').map(str::trim).collect();
    let fits = |a: &&At| (0..want.len()).any(|k| a.path[..] == want[k..]) || a.path.ends_with(&want);
    all.iter().filter(fits).max_by_key(|a| (a.file == from.file, a.path.iter().zip(&from.path).take_while(|(x, y)| x == y).count()))
}

struct Hooked<'a> {
    name: &'a str,
    ret: &'a str,
    params: String,
    args: String,
}

fn hooked<'a>(at: &At<'a>, src: &'a str) -> Vec<Hooked<'a>> {
    at.td
        .members
        .iter()
        .filter_map(|m| {
            let Member::Method { name, return_ty, params, attributes, modifiers, generic_params, .. } = m else { return None };
            if !generic_params.is_empty() || !modifiers.iter().any(|(m, _)| *m == Modifier::Static) || hook_of(attributes, src).is_none() {
                return None;
            }
            let (mut ps, mut args) = (Vec::new(), Vec::new());
            for p in params {
                let n = p.name?.text(src);
                let by = match p.modifier {
                    None => "",
                    Some((ParamModifier::Ref, _)) => "ref ",
                    Some((ParamModifier::Out, _)) => "out ",
                    Some(_) => return None,
                };
                let ty = p.ty.span().text(src);
                ps.push(format!("{by}{ty} {n}"));
                args.push(format!("{by}{n}"));
            }
            Some(Hooked { name: name.text(src), ret: return_ty.span().text(src), params: ps.join(", "), args: args.join(", ") })
        })
        .collect()
}

pub(crate) fn hook_edits(inputs: &[(&str, &CompUnit)]) -> Vec<Edits> {
    let mut out: Vec<Edits> = vec![Vec::new(); inputs.len()];
    if !inputs.iter().any(|(src, _)| src.contains("StaticHook(")) {
        return out;
    }
    let mut all: Vec<At> = Vec::new();
    for (file, (src, unit)) in inputs.iter().enumerate() {
        tops(&unit.items, &mut |td| gather(td, src, file, &[], &mut all));
    }
    for at in &all {
        let src = inputs[at.file].0;
        let Some(a) = hook_of(&at.td.attributes, src) else { continue };
        let end = at.td.span.hi as usize;
        if end == 0 || src.as_bytes().get(end - 1) != Some(&b'}') {
            continue;
        }
        let mut text = String::new();
        match named(a, src)[..] {
            [from] => {
                let Some(of) = find(&all, at, from) else { continue };
                let whole = of.path.join(".");
                for h in hooked(of, inputs[of.file].0) {
                    let Hooked { name, ret, params, args } = h;
                    let (give, done) = if ret == "void" { ("", " return;") } else { ("return ", "") };
                    text.push_str(&format!(
                        " public static function {ret}({params}) s{name}; public static {ret} {name}({params}) {{ if (s{name} != null) {{ {give}s{name}({args});{done} }} {give}{whole}.{name}({args}); }}"
                    ));
                }
            }
            [hook, mine] => {
                let (Some(hook), Some(mine)) = (find(&all, at, hook), find(&all, at, mine)) else { continue };
                let hsrc = inputs[hook.file].0;
                let Some(under) = hook_of(&hook.td.attributes, hsrc).and_then(|a| find(&all, hook, named(a, hsrc).first()?)) else { continue };
                let (h, m, u) = (hook.path.join("."), mine.path.join("."), under.path.join("."));
                let mut set = String::new();
                for Hooked { name, ret, params, .. } in hooked(mine, inputs[mine.file].0) {
                    text.push_str(&format!(" public static function {ret}({params}) s{name};"));
                    set.push_str(&format!(" s{name} = => {u}.{name}; if ({h}.s{name} != null) {{ s{name} = {h}.s{name}; }} {h}.s{name} = => {m}.{name};"));
                }
                text.push_str(&format!(" static this() {{{set} }}"));
            }
            _ => continue,
        }
        out[at.file].push((end - 1, end - 1, text + " "));
    }
    out
}

/// N47: what a generic conversion operator is called where the checks found
/// one to be meant: `Rect<float>.__NewBFConvert<int32>(r)`.
pub(crate) const CONVERT: &str = "__NewBFConvert";

/// `operator implicit<T>` gets that name, in a program that has such a call.
pub(crate) fn convert_edits(inputs: &[(&str, &CompUnit)]) -> Vec<Edits> {
    let mut out: Vec<Edits> = vec![Vec::new(); inputs.len()];
    if !inputs.iter().any(|(src, _)| src.contains("__NewBFConvert<")) {
        return out;
    }
    for ((src, unit), out) in inputs.iter().zip(&mut out) {
        crate::const_type::each_type(&unit.items, &mut |td| {
            for m in &td.members {
                if let Member::Method { name, generic_params, .. } = m
                    && !generic_params.is_empty()
                    && crate::check::converts_by_name(name.text(src))
                {
                    out.push((name.lo as usize, name.hi as usize, CONVERT.into()));
                }
            }
        });
    }
    out
}
