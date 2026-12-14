//! N31: `using` fields and anonymous member types, as source rewrites in the
//! generator pre-pass (the N30 precedent: anonymous subclasses, `append`).
//!
//! * A `using` field or property (`using public ClassA mA;`,
//!   `using public ClassB B => sB;`, `using public static ClassA sA;`) makes
//!   the members of its type reachable as members of the owner. Each
//!   forwarded member becomes a real member of the owner, appended before its
//!   closing brace on the last line: a field or property becomes a property
//!   (`public int mX { get => mC.mX; set => mC.mX = value; }`), a method a
//!   method calling through (`public int M(int a) => mC.M(a);`), a static a
//!   static reached through the type. Members forwarded into a type are
//!   forwarded on again by a `using` of that type, so chains work.
//! * An enum reached through `using` also forwards `Underlying` and
//!   `UnderlyingRef` (the latter assignable: `h.UnderlyingRef = 0`).
//! * A name-less field (`public using Coords;`, `public struct { … };`) gets
//!   a hidden name and forwards like a `using` field.
//! * An anonymous type in member type position (`[Union] struct { … } mVals;`,
//!   `enum { Left, Right } GetDirection()`) is hoisted to a nested type
//!   `__NewBFAnonT_<file>_<offset>` declared on the owner's last line; the
//!   member keeps its line (the replaced text keeps its newlines).
//!
//! **Decided:** the owner's own members (and its bases') win over forwarded
//! ones; among `using` members the first declared wins. Only members with an
//! explicit `public`, `protected` or `internal` are forwarded (Beef's default
//! is private). Generic members, indexers, operators and members of generic
//! types are not forwarded.

use crate::fxmap::{HashMap, HashSet};

use newbf_parser::{AccessorKind, Item, Member, MethodBody, Modifier, ParamModifier, Type as AstType, TypeDecl, TypeKind};

/// One member a type offers through `using`, with its type text resolvable
/// from that type's scope.
#[derive(Clone, Debug)]
struct Offer {
    name: String,
    is_static: bool,
    kind: OfferKind,
}

#[derive(Clone, Debug)]
enum OfferKind {
    /// A field or property: its type and whether it can be read / written.
    Value { ty: String, get: bool, set: bool },
    /// A method: return type text, parameter list text, argument list text.
    Method { ret: String, params: String, args: String },
}

#[derive(Clone, Debug)]
struct UsingDecl {
    /// The field or property name (the hidden name for a name-less field).
    name: String,
    /// The type text as written.
    ty: String,
    is_static: bool,
    /// `true` for a property (a struct reached through a getter cannot be
    /// stored into).
    is_prop: bool,
}

#[derive(Default, Debug)]
pub(crate) struct TInfo {
    kind: Option<TypeKind>,
    /// N40: an enum whose cases are numbers.
    plain: bool,
    generic: bool,
    own: Vec<Offer>,
    /// Every member name declared in the type (any access).
    names: HashSet<String>,
    usings: Vec<UsingDecl>,
    bases: Vec<String>,
    underlying: Option<String>,
    /// N31: the type's attributes: simple name, positional argument texts,
    /// named `(member, value)` texts.
    pub(crate) attrs: Vec<AttrText>,
    /// N33: every method declared in the type, in order (name, explicit
    /// parameter count, static), for comptime `GetMethod`/`GetMethods`
    /// (method_fold.rs).
    pub(crate) methods: Vec<(String, usize, bool)>,
    /// N34: every instance constructor the type declares: its parameters'
    /// text, the arguments that forward them, its parameter count.
    pub(crate) ctors: Vec<(String, String, usize)>,
    /// N42: the namespace it is in.
    pub(crate) ns: String,
    /// N42: the attributes of its fields, and of its methods (`true`).
    pub(crate) member_attrs: Vec<(bool, String, AttrText)>,
    /// N46: those of its methods' parameters.
    pub(crate) param_attrs: Vec<ParamAttr>,
}

/// N46: an attribute of the parameter `at` of the method `name`, which takes
/// `count`.
#[derive(Clone, Debug)]
pub(crate) struct ParamAttr {
    pub(crate) name: String,
    pub(crate) count: usize,
    pub(crate) at: usize,
    pub(crate) attr: AttrText,
}

#[derive(Clone, Debug)]
pub(crate) struct AttrText {
    pub(crate) name: String,
    pub(crate) pos: Vec<String>,
    pub(crate) named: Vec<(String, String)>,
}

/// The program's types by nested path (`Outer.Inner`, namespaces left out).
#[derive(Default)]
pub(crate) struct UsingIndex {
    types: HashMap<String, TInfo>,
    /// Whether any input has a `using` member, a name-less field or an
    /// anonymous member type (the fast path skips everything otherwise).
    any: bool,
}

fn hidden_field_name(file: usize, lo: u32) -> String {
    format!("__newbf_using_{file}_{lo}")
}

fn anon_type_name(file: usize, lo: u32) -> String {
    format!("__NewBFAnonT_{file}_{lo}")
}

fn has_mod(mods: &[(Modifier, newbf_lexer::Span)], m: Modifier) -> bool {
    mods.iter().any(|(x, _)| *x == m)
}

fn is_visible(mods: &[(Modifier, newbf_lexer::Span)]) -> bool {
    mods.iter().any(|(x, _)| matches!(x, Modifier::Public | Modifier::Protected | Modifier::Internal))
}

fn squash(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

/// Whether the source between a member's start and its type has the word
/// `using` (the parser keeps the flag for fields only).
fn written_using(src: &str, lo: u32, ty_lo: u32) -> bool {
    src.get(lo as usize..ty_lo as usize)
        .is_some_and(|t| t.split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| w == "using"))
}

pub(crate) fn join(prefix: &str, name: &str) -> String {
    if prefix.is_empty() { name.to_string() } else { format!("{prefix}.{name}") }
}

/// The text of a parameter list and of the arguments that pass it on.
fn forward_params(params: &[newbf_parser::Param], src: &str) -> Option<(String, String)> {
    let mut ps = Vec::new();
    let mut args = Vec::new();
    for p in params {
        let pn = p.name?;
        ps.push(p.span.text(src).to_string());
        let pre = match p.modifier {
            Some((ParamModifier::Ref, _)) => "ref ",
            Some((ParamModifier::Out, _)) => "out ",
            Some((ParamModifier::In, _)) => "in ",
            _ => "",
        };
        args.push(format!("{pre}{}", pn.text(src)));
    }
    Some((ps.join(", "), args.join(", ")))
}

fn attr_texts(attributes: &[newbf_parser::Attribute], src: &str) -> Vec<AttrText> {
    let mut out = Vec::new();
    for a in attributes {
        let AstType::Path { segments, .. } = &a.name else { continue };
        let Some(last) = segments.last() else { continue };
        let mut at = AttrText { name: last.name.text(src).to_string(), pos: Vec::new(), named: Vec::new() };
        for x in &a.args {
            match x {
                newbf_parser::Expr::Assign { target, value, .. } => {
                    at.named.push((target.span().text(src).to_string(), value.span().text(src).to_string()))
                }
                _ => at.pos.push(x.span().text(src).to_string()),
            }
        }
        out.push(at);
    }
    out
}

impl UsingIndex {
    /// N42: the types that carry the attribute `want`, by name, and the
    /// fields and methods that do.
    pub(crate) fn carriers<'i>(&'i self, want: &'i str) -> impl Iterator<Item = (String, Option<(bool, &'i str)>, &'i AttrText)> {
        let is = move |a: &AttrText| a.name == want || format!("{}Attribute", a.name) == want;
        let mut all: Vec<(&String, &TInfo)> = self.types.iter().filter(|(p, i)| !i.generic || !p.contains('.')).collect();
        all.sort_by_key(|(p, _)| *p);
        all.into_iter().flat_map(move |(path, i)| {
            // (N43: `Box<` is any `Box<…>`.)
            let full = join(&i.ns, path) + if i.generic { "<" } else { "" };
            let own = full.clone();
            (i.attrs.iter().filter(move |a| is(a)).map(move |a| (own.clone(), None, a)))
                .chain(i.member_attrs.iter().filter(move |(_, _, a)| is(a)).map(move |(m, n, a)| (full.clone(), Some((*m, n.as_str())), a)))
        })
    }

    /// N46: the parameters that carry the attribute `want`, with their types.
    pub(crate) fn param_carriers(&self, want: &str) -> Vec<(String, &ParamAttr)> {
        let is = |a: &AttrText| a.name == want || format!("{}Attribute", a.name) == want;
        let mut all: Vec<(&String, &TInfo)> = self.types.iter().filter(|(_, i)| !i.generic && !i.param_attrs.is_empty()).collect();
        all.sort_by_key(|(p, _)| *p);
        all.into_iter().flat_map(|(path, i)| i.param_attrs.iter().filter(|a| is(&a.attr)).map(move |a| (join(&i.ns, path), a))).collect()
    }

    fn set_ns(&mut self, td: &TypeDecl, src: &str, prefix: &str, ns: &str) {
        let path = join(prefix, td.name.text(src));
        for m in &td.members {
            if let Member::Nested(inner) = m {
                self.set_ns(inner, src, &path, ns);
            }
        }
        if td.kind != TypeKind::Extension
            && let Some(i) = self.types.get_mut(&path)
        {
            i.ns = ns.to_string();
        }
    }

    pub(crate) fn build(inputs: &[(&str, &newbf_parser::CompUnit)]) -> UsingIndex {
        let mut ix = UsingIndex::default();
        for (fi, (src, unit)) in inputs.iter().enumerate() {
            ix.walk_items(&unit.items, src, fi, "", "");
        }
        ix
    }

    fn walk_items(&mut self, items: &[Item], src: &str, fi: usize, prefix: &str, ns: &str) {
        let mut ns = ns.to_string();
        for it in items {
            match it {
                Item::Namespace { body, path, .. } => {
                    let inner = join(&ns, &squash(path.span().text(src)));
                    match body {
                        Some(body) => self.walk_items(body, src, fi, prefix, &inner),
                        None => ns = inner,
                    }
                }
                Item::Type(td) => {
                    self.add_type(td, src, fi, prefix);
                    self.set_ns(td, src, prefix, &ns);
                }
                _ => {}
            }
        }
    }

    fn add_type(&mut self, td: &TypeDecl, src: &str, fi: usize, prefix: &str) {
        let name = td.name.text(src);
        let path = join(prefix, name);
        let mut info = TInfo { generic: !td.generic_params.is_empty(), ..TInfo::default() };
        if td.kind != TypeKind::Extension {
            info.kind = Some(td.kind);
            info.plain = is_plain_enum(td);
        }
        for b in &td.bases {
            if td.kind == TypeKind::Enum {
                info.underlying = Some(b.span().text(src).to_string());
            } else {
                info.bases.push(squash(b.span().text(src)));
            }
        }
        for m in &td.members {
            self.add_member(m, src, fi, &path, &mut info);
        }
        if !enum_getters(td, src, td.kind == TypeKind::Extension).is_empty() {
            self.any = true;
        }
        info.attrs = attr_texts(&td.attributes, src);
        for m in &td.members {
            let (method, names, attributes) = match m {
                Member::Field { name, attributes, .. } => (false, name, attributes),
                Member::Method { name, attributes, .. } => (true, name, attributes),
                _ => continue,
            };
            let of = attr_texts(attributes, src).into_iter().map(|a| (method, names.text(src).to_string(), a));
            info.member_attrs.extend(of);
            let Member::Method { name, params, .. } = m else { continue };
            for (at, p) in params.iter().enumerate().filter(|(_, p)| !p.attributes.is_empty()) {
                let of = attr_texts(&p.attributes, src).into_iter();
                info.param_attrs.extend(of.map(|attr| ParamAttr { name: name.text(src).to_string(), count: params.len(), at, attr }));
            }
        }
        let e = self.types.entry(path).or_default();
        if info.kind.is_some() {
            e.kind = info.kind;
            e.plain = info.plain;
            e.generic = info.generic;
            e.bases = info.bases;
            e.underlying = info.underlying;
        }
        e.own.extend(info.own);
        e.attrs.extend(info.attrs);
        e.member_attrs.extend(info.member_attrs);
        e.param_attrs.extend(info.param_attrs);
        e.methods.extend(info.methods);
        e.ctors.extend(info.ctors);
        e.names.extend(info.names);
        e.usings.extend(info.usings);
    }

    fn anon_types(&mut self, ty: &AstType, src: &str, fi: usize, path: &str) -> Option<String> {
        if let AstType::Anonymous(inner) = ty {
            self.any = true;
            let n = anon_type_name(fi, inner.span.lo);
            let mut td = (**inner).clone();
            // The hoisted declaration has a name only after the rewrite; index
            // it under that name now.
            let mut info = TInfo { kind: Some(td.kind), ..TInfo::default() };
            for b in &td.bases {
                if td.kind == TypeKind::Enum {
                    info.underlying = Some(b.span().text(src).to_string());
                }
            }
            let p = join(path, &n);
            for m in std::mem::take(&mut td.members) {
                self.add_member(&m, src, fi, &p, &mut info);
            }
            self.types.insert(p, info);
            return Some(n);
        }
        None
    }

    fn add_member(&mut self, m: &Member, src: &str, fi: usize, path: &str, info: &mut TInfo) {
        match m {
            Member::Field { span, modifiers, ty, name, is_using, .. } => {
                let anon = self.anon_types(ty, src, fi, path);
                let nameless = name.lo == name.hi;
                let fname = if nameless { hidden_field_name(fi, span.lo) } else { name.text(src).to_string() };
                let tyt = anon.clone().unwrap_or_else(|| ty.span().text(src).to_string());
                let is_static = has_mod(modifiers, Modifier::Static) || has_mod(modifiers, Modifier::Const);
                if *is_using || nameless {
                    self.any = true;
                    info.usings.push(UsingDecl { name: fname.clone(), ty: tyt.clone(), is_static, is_prop: false });
                }
                info.names.insert(fname.clone());
                if is_visible(modifiers) && !nameless {
                    let ro = has_mod(modifiers, Modifier::ReadOnly) || has_mod(modifiers, Modifier::Const);
                    info.own.push(Offer {
                        name: fname,
                        is_static,
                        kind: OfferKind::Value { ty: tyt, get: true, set: !ro },
                    });
                }
            }
            Member::Property { span, modifiers, ty, name, accessors, index_params, explicit_iface, .. } => {
                let anon = self.anon_types(ty, src, fi, path);
                let pname = name.text(src).to_string();
                info.names.insert(pname.clone());
                if !index_params.is_empty() || explicit_iface.is_some() {
                    return;
                }
                let tyt = anon.unwrap_or_else(|| ty.span().text(src).to_string());
                let is_static = has_mod(modifiers, Modifier::Static);
                if written_using(src, span.lo, ty.span().lo) {
                    self.any = true;
                    info.usings.push(UsingDecl { name: pname.clone(), ty: tyt.clone(), is_static, is_prop: true });
                }
                if is_visible(modifiers) && !tyt.trim_start().starts_with("ref ") {
                    let get = accessors.iter().any(|a| a.kind == AccessorKind::Get);
                    let set = accessors.iter().any(|a| a.kind == AccessorKind::Set);
                    info.own.push(Offer { name: pname, is_static, kind: OfferKind::Value { ty: tyt, get, set } });
                }
            }
            Member::Method { modifiers, return_ty, name, generic_params, params, explicit_iface, .. } => {
                let anon = self.anon_types(return_ty, src, fi, path);
                let mname = name.text(src).to_string();
                info.names.insert(mname.clone());
                if src.get(name.lo as usize..name.hi as usize) != Some("operator") {
                    info.methods.push((mname.clone(), params.len(), has_mod(modifiers, Modifier::Static)));
                }
                if !generic_params.is_empty()
                    || explicit_iface.is_some()
                    || !is_visible(modifiers)
                    || !mname.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_')
                    || src.get(name.lo as usize..name.hi as usize) == Some("operator")
                {
                    return;
                }
                let Some((ps, args)) = forward_params(params, src) else { return };
                let ret = anon.unwrap_or_else(|| return_ty.span().text(src).to_string());
                info.own.push(Offer {
                    name: mname,
                    is_static: has_mod(modifiers, Modifier::Static),
                    kind: OfferKind::Method { ret, params: ps, args },
                });
            }
            Member::Constructor { modifiers, params, .. } if !has_mod(modifiers, Modifier::Static) => {
                let Some((ps, args)) = forward_params(params, src) else { return };
                info.ctors.push((ps, args, params.len()));
            }
            Member::EnumCase { name, .. } => {
                info.names.insert(name.text(src).to_string());
            }
            Member::Mixin { name, .. } => {
                info.names.insert(name.text(src).to_string());
            }
            Member::Nested(td) => self.add_type(td, src, fi, path),
            _ => {}
        }
    }

    pub(crate) fn info(&self, key: &str) -> Option<&TInfo> {
        self.types.get(key)
    }

    pub(crate) fn is_struct(&self, key: &str) -> bool {
        self.types.get(key).is_some_and(|i| i.kind == Some(TypeKind::Struct))
    }

    pub(crate) fn is_class(&self, key: &str) -> bool {
        self.types.get(key).is_some_and(|i| i.kind == Some(TypeKind::Class))
    }

    /// The index key a type text written in `from` names.
    pub(crate) fn resolve(&self, from: &str, ty: &str) -> Option<String> {
        let t = squash(ty);
        if t.is_empty() || t.contains(['<', '*', '[', '?', '(']) {
            return None;
        }
        let mut tails = vec![t.as_str()];
        let mut rest = t.as_str();
        while let Some((_, r)) = rest.split_once('.') {
            tails.push(r);
            rest = r;
        }
        for tail in tails {
            let mut p = from.to_string();
            loop {
                let key = join(&p, tail);
                if self.types.contains_key(&key) {
                    return Some(key);
                }
                if p.is_empty() {
                    break;
                }
                p = p.rsplit_once('.').map_or(String::new(), |(a, _)| a.to_string());
            }
        }
        None
    }

    /// Every member name of `path` and its bases.
    fn all_names(&self, path: &str, seen: &mut HashSet<String>) -> HashSet<String> {
        let mut out = HashSet::default();
        if !seen.insert(path.to_string()) {
            return out;
        }
        let Some(info) = self.types.get(path) else { return out };
        out.extend(info.names.iter().cloned());
        for b in &info.bases {
            if let Some(k) = self.resolve(path, b) {
                out.extend(self.all_names(&k, seen));
            }
        }
        out
    }
}

/// Memoized forwarding: what each type offers (own, bases', forwarded) and
/// the member text forwarded into it.
struct Fwd<'a> {
    ix: &'a UsingIndex,
    offers: HashMap<String, Vec<Offer>>,
    texts: HashMap<String, String>,
    busy: HashSet<String>,
    /// Types whose forwarders were already emitted (a type and its
    /// extensions share one index entry).
    emitted: HashSet<String>,
}

impl<'a> Fwd<'a> {
    fn offers_of(&mut self, path: &str) -> Vec<Offer> {
        if let Some(o) = self.offers.get(path) {
            return o.clone();
        }
        if !self.busy.insert(path.to_string()) {
            return Vec::new();
        }
        let ix = self.ix;
        let Some(info) = ix.types.get(path) else {
            self.busy.remove(path);
            return Vec::new();
        };
        let mut out: Vec<Offer> = info.own.clone();
        let mut have: HashSet<String> = out.iter().map(|o| o.name.clone()).collect();
        for b in info.bases.clone() {
            if let Some(k) = ix.resolve(path, &b) {
                for o in self.offers_of(&k) {
                    if have.insert(o.name.clone()) {
                        out.push(qualify(ix, &k, &b, o));
                    }
                }
            }
        }
        let (fwd, text) = self.forwards(path);
        for o in fwd {
            if have.insert(o.name.clone()) {
                out.push(o);
            }
        }
        self.texts.insert(path.to_string(), text);
        self.busy.remove(path);
        self.offers.insert(path.to_string(), out.clone());
        out
    }

    /// The members forwarded into `path` through its `using` members, and
    /// their declarations.
    fn forwards(&mut self, path: &str) -> (Vec<Offer>, String) {
        let ix = self.ix;
        let Some(info) = ix.types.get(path) else { return (Vec::new(), String::new()) };
        if info.usings.is_empty() {
            return (Vec::new(), String::new());
        }
        let mut taken = ix.all_names(path, &mut HashSet::default());
        let mut out = Vec::new();
        let mut text = String::new();
        for u in info.usings.clone() {
            let Some(k) = ix.resolve(path, &u.ty) else { continue };
            let Some(tinfo) = ix.types.get(&k) else { continue };
            if tinfo.generic {
                continue;
            }
            let is_class = matches!(tinfo.kind, Some(TypeKind::Class));
            let mut offers = self.offers_of(&k);
            if matches!(tinfo.kind, Some(TypeKind::Enum)) {
                let ut = tinfo.underlying.clone().unwrap_or_else(|| "int".to_string());
                for (n, set) in [("Underlying", false), ("UnderlyingRef", true)] {
                    offers.push(Offer {
                        name: n.to_string(),
                        is_static: false,
                        kind: OfferKind::Value { ty: ut.clone(), get: true, set },
                    });
                }
            }
            for o in offers {
                if !taken.insert(o.name.clone()) {
                    continue;
                }
                let o = qualify(ix, &k, &u.ty, o);
                let (recv, is_static) = if o.is_static { (u.ty.clone(), true) } else { (u.name.clone(), u.is_static) };
                let st = if is_static { "static " } else { "" };
                let n = &o.name;
                match &o.kind {
                    OfferKind::Value { ty, get, set } => {
                        let enum_ref = n == "UnderlyingRef" && matches!(tinfo.kind, Some(TypeKind::Enum));
                        let storable = o.is_static || is_class || !u.is_prop || u.is_static;
                        let mut acc = String::new();
                        if *get {
                            if enum_ref {
                                acc.push_str(&format!("get => {recv}.Underlying; "));
                            } else {
                                acc.push_str(&format!("get => {recv}.{n}; "));
                            }
                        }
                        if *set && storable {
                            if enum_ref {
                                acc.push_str(&format!("set => {recv} = ({})value; ", u.ty));
                            } else {
                                acc.push_str(&format!("set => {recv}.{n} = value; "));
                            }
                        }
                        if acc.is_empty() {
                            continue;
                        }
                        text.push_str(&format!(" public {st}{ty} {n} {{ {acc}}}"));
                        out.push(Offer {
                            name: n.clone(),
                            is_static,
                            kind: OfferKind::Value { ty: ty.clone(), get: *get, set: *set && storable },
                        });
                    }
                    OfferKind::Method { ret, params, args } => {
                        text.push_str(&format!(" public {st}{ret} {n}({params}) => {recv}.{n}({args});"));
                        out.push(Offer { name: n.clone(), is_static, kind: o.kind.clone() });
                    }
                }
            }
        }
        (out, text)
    }
}

/// An offer of type `k` (written `written` in the receiving scope) with its
/// type text made resolvable from the receiving scope: a type nested in `k`
/// is prefixed with `written.`.
fn qualify(ix: &UsingIndex, k: &str, written: &str, mut o: Offer) -> Offer {
    let fix = |t: &str| -> String {
        let s = t.trim();
        let first: String = s.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
        if !first.is_empty() && ix.types.contains_key(&join(k, &first)) {
            format!("{}.{s}", written.trim())
        } else {
            s.to_string()
        }
    };
    match &mut o.kind {
        OfferKind::Value { ty, .. } => *ty = fix(ty),
        OfferKind::Method { ret, .. } => *ret = fix(ret),
    }
    o
}

/// The rewrite state shared by every file of one program.
pub(crate) struct UsingRewrite<'a>(Fwd<'a>);

impl<'a> UsingRewrite<'a> {
    pub(crate) fn new(ix: &'a UsingIndex) -> Self {
        UsingRewrite(Fwd { ix, offers: HashMap::default(), texts: HashMap::default(), busy: HashSet::default(), emitted: HashSet::default() })
    }

    /// The edits for one file: `(lo, hi, text)`.
    pub(crate) fn edits(&mut self, items: &[Item], src: &str, fi: usize) -> Vec<(usize, usize, String)> {
        let mut out = Vec::new();
        if !self.0.ix.any {
            return out;
        }
        walk_edit_items(items, src, fi, "", &mut self.0, &mut out);
        out
    }
}

fn walk_edit_items(items: &[Item], src: &str, fi: usize, prefix: &str, fwd: &mut Fwd, out: &mut Vec<(usize, usize, String)>) {
    for it in items {
        match it {
            Item::Namespace { body: Some(body), .. } => walk_edit_items(body, src, fi, prefix, fwd, out),
            Item::Type(td) => type_edits(td, src, fi, prefix, fwd, out),
            _ => {}
        }
    }
}

/// The text of an anonymous type as a nested declaration named `n`, on one
/// line (line comments dropped).
fn hoisted_decl(inner: &TypeDecl, attrs: &str, n: &str, src: &str) -> Option<String> {
    let t = src.get(inner.span.lo as usize..inner.span.hi as usize)?;
    let kw = inner.kind.as_str();
    let rest = t.strip_prefix(kw)?;
    let mut flat = String::new();
    for line in rest.lines() {
        let l = match line.find("//") {
            Some(i) => &line[..i],
            None => line,
        };
        flat.push_str(l);
        flat.push(' ');
    }
    let end = if flat.trim_end().ends_with('}') { "" } else { ";" };
    Some(format!(" {attrs}public {kw} {n}{flat}{end}"))
}

fn type_edits(td: &TypeDecl, src: &str, fi: usize, prefix: &str, fwd: &mut Fwd, out: &mut Vec<(usize, usize, String)>) {
    let path = join(prefix, td.name.text(src));
    let close = td.span.hi as usize;
    if close == 0 || src.as_bytes().get(close - 1) != Some(&b'}') {
        return;
    }
    let of_enum = td.kind == TypeKind::Extension && fwd.ix.types.get(&path).is_some_and(|i| i.plain);
    let mut tail = enum_getters(td, src, of_enum);
    for m in &td.members {
        let (ty, attrs) = match m {
            Member::Field { ty, attributes, span, name, .. } => {
                if name.lo == name.hi {
                    // A name-less field: give it its hidden name.
                    let at = ty.span().hi as usize;
                    out.push((at, at, format!(" {}", hidden_field_name(fi, span.lo))));
                }
                (ty, attributes)
            }
            Member::Property { ty, attributes, .. } => (ty, attributes),
            Member::Method { return_ty, attributes, .. } => (return_ty, attributes),
            Member::Nested(inner) => {
                type_edits(inner, src, fi, &path, fwd, out);
                continue;
            }
            _ => continue,
        };
        if let AstType::Anonymous(inner) = ty {
            let n = anon_type_name(fi, inner.span.lo);
            let mut a = String::new();
            for at in attrs {
                if let AstType::Path { segments, .. } = &at.name
                    && let Some(s) = segments.last()
                    && matches!(s.name.text(src), "Union" | "CRepr" | "Packed" | "Ordered")
                {
                    a.push_str(&format!("[{}] ", at.span.text(src)));
                }
            }
            let Some(decl) = hoisted_decl(inner, &a, &n, src) else { continue };
            let old = src.get(inner.span.lo as usize..inner.span.hi as usize).unwrap_or("");
            let nl = old.matches('\n').count();
            out.push((inner.span.lo as usize, inner.span.hi as usize, format!("{n}{}", "\n".repeat(nl))));
            tail.push_str(&decl);
        }
    }
    let main_elsewhere = td.kind == TypeKind::Extension
        && fwd.ix.types.get(&path).is_some_and(|i| i.kind.is_some());
    if td.kind != TypeKind::Interface && !main_elsewhere && fwd.emitted.insert(path.clone()) {
        fwd.offers_of(&path);
        if let Some(t) = fwd.texts.get(&path)
            && !t.is_empty()
        {
            tail.push_str(t);
        }
    }
    if !tail.is_empty() {
        out.push((close - 1, close - 1, format!("{tail} ")));
    }
}

pub(crate) fn is_plain_enum(td: &TypeDecl) -> bool {
    td.kind == TypeKind::Enum
        && td.generic_params.is_empty()
        && !td.members.iter().any(|m| matches!(m, Member::EnumCase { payload, .. } if !payload.is_empty()))
}

/// N31: a plain enum's properties as methods `get_X` (NewBF lowers a plain
/// enum's methods with `this` its value; a property read on an enum value
/// calls `get_X`). `extends`: `td` is an extension of such an enum.
fn enum_getters(td: &TypeDecl, src: &str, extends: bool) -> String {
    let mut out = String::new();
    if !extends && !is_plain_enum(td) {
        return out;
    }
    for m in &td.members {
        let Member::Property { modifiers, ty, name, accessors, index_params, explicit_iface: None, .. } = m else { continue };
        if !index_params.is_empty() {
            continue;
        }
        for a in accessors {
            let body = match &a.body {
                MethodBody::Expr(e) => format!("=> {};", e.span().text(src)),
                MethodBody::Block(b) => b.span().text(src).to_string(),
                MethodBody::None => continue,
            };
            if body.contains("//") {
                continue;
            }
            let st = if has_mod(modifiers, Modifier::Static) { "static " } else { "" };
            let body = body.replace('\n', " ");
            let (ty, name) = (ty.span().text(src), name.text(src));
            // N44: and `set`.
            let change = if has_mod(&a.modifiers, Modifier::Mut) || has_mod(modifiers, Modifier::Mut) { "mut " } else { "" };
            out.push_str(&match a.kind {
                AccessorKind::Get => format!(" public {st}{ty} get_{name}() {change}{body}"),
                AccessorKind::Set => format!(" public {st}void set_{name}({ty} value) {change}{body}"),
            });
        }
    }
    out
}
