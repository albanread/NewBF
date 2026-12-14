//! The types of the source, and the declarations they name.

use std::rc::Rc;

use newbf_lexer::Span;
use newbf_parser::{
    Attribute, CompUnit, Expr, GenericParam, Item, Member, Modifier, Param, ParamModifier, Type, TypeDecl, TypeKind,
};

use crate::fxmap::HashMap;

/// A primitive type, as it is written: `int` is not `int64`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Prim {
    Bool,
    I8,
    I16,
    I32,
    I64,
    Int,
    U8,
    U16,
    U32,
    U64,
    UInt,
    C8,
    C16,
    C32,
    F32,
    F64,
}

impl Prim {
    /// N41: whether upstream's type of this number has the interface `name`,
    /// if that is one of those that only the number types have.
    pub fn is_a(self, name: &str) -> Option<bool> {
        let signed = matches!(self, Prim::I8 | Prim::I16 | Prim::I32 | Prim::I64);
        let unsigned = matches!(self, Prim::U8 | Prim::U16 | Prim::U32 | Prim::U64 | Prim::UInt);
        let float = matches!(self, Prim::F32 | Prim::F64);
        let int = signed || unsigned || self == Prim::Int;
        Some(match name {
            "IInteger" => int,
            "IFloating" => float,
            "INumeric" => int || float,
            "ISigned" => signed || float,
            "IUnsigned" => unsigned,
            "ICharacter" => matches!(self, Prim::C8 | Prim::C16 | Prim::C32),
            "IDisposable" => false,
            _ => return None,
        })
    }

    pub fn of(name: &str) -> Option<Prim> {
        Some(match name {
            "bool" => Prim::Bool,
            "int8" => Prim::I8,
            "int16" => Prim::I16,
            "int32" => Prim::I32,
            "int64" => Prim::I64,
            "int" => Prim::Int,
            "uint8" => Prim::U8,
            "uint16" => Prim::U16,
            "uint32" => Prim::U32,
            "uint64" => Prim::U64,
            "uint" => Prim::UInt,
            "char8" => Prim::C8,
            "char16" => Prim::C16,
            "char32" => Prim::C32,
            "float" => Prim::F32,
            "double" => Prim::F64,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Prim::Bool => "bool",
            Prim::I8 => "int8",
            Prim::I16 => "int16",
            Prim::I32 => "int32",
            Prim::I64 => "int64",
            Prim::Int => "int",
            Prim::U8 => "uint8",
            Prim::U16 => "uint16",
            Prim::U32 => "uint32",
            Prim::U64 => "uint64",
            Prim::UInt => "uint",
            Prim::C8 => "char8",
            Prim::C16 => "char16",
            Prim::C32 => "char32",
            Prim::F32 => "float",
            Prim::F64 => "double",
        }
    }

    /// The corlib struct with its members.
    pub fn struct_name(self) -> &'static str {
        match self {
            Prim::Bool => "Boolean",
            Prim::I8 => "Int8",
            Prim::I16 => "Int16",
            Prim::I32 => "Int32",
            Prim::I64 | Prim::Int => "Int64",
            Prim::U8 => "UInt8",
            Prim::U16 => "UInt16",
            Prim::U32 => "UInt32",
            Prim::U64 | Prim::UInt => "UInt64",
            Prim::C8 => "Char8",
            Prim::C16 => "Char16",
            Prim::C32 => "Char32",
            Prim::F32 => "Float",
            Prim::F64 => "Double",
        }
    }

    pub fn is_char(self) -> bool {
        matches!(self, Prim::C8 | Prim::C16 | Prim::C32)
    }

    pub fn is_float(self) -> bool {
        matches!(self, Prim::F32 | Prim::F64)
    }

    /// An integer that is not a character.
    pub fn is_int(self) -> bool {
        !self.is_char() && !self.is_float() && self != Prim::Bool
    }

    pub fn is_signed(self) -> bool {
        matches!(self, Prim::I8 | Prim::I16 | Prim::I32 | Prim::I64 | Prim::Int | Prim::F32 | Prim::F64)
    }

    pub fn size(self) -> u32 {
        match self {
            Prim::Bool | Prim::I8 | Prim::U8 | Prim::C8 => 1,
            Prim::I16 | Prim::U16 | Prim::C16 => 2,
            Prim::I32 | Prim::U32 | Prim::C32 | Prim::F32 => 4,
            _ => 8,
        }
    }

    /// Whether the whole number `n` is one of its values.
    pub fn has_room(self, n: i128) -> bool {
        let (lo, hi) = self.ends();
        self.is_float() || self == Prim::Bool || n >= lo && n <= hi
    }

    /// The least and the greatest whole number of it.
    pub fn ends(self) -> (i128, i128) {
        let bits = self.size() * 8;
        if self.is_signed() { (-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1) } else { (0, (1i128 << bits) - 1) }
    }

    /// Whether the number `n` has room in it, where one is wanted.
    pub fn holds(self, n: i128) -> bool {
        if !self.is_int() {
            return self.is_float() || n == 0 && self.is_char();
        }
        let bits = self.size() * 8;
        if self.is_signed() {
            // Upstream takes any constant into an `int64`.
            bits == 64 || (n >= -(1i128 << (bits - 1)) && n < (1i128 << (bits - 1)))
        } else {
            n >= 0 && n < (1i128 << bits)
        }
    }
}

/// The types of all the parameters of a function type that has a `ref` or an
/// `out` one, for what `out var x` declares, and whether the last is a
/// `params` one; N43: a bit for each that a call writes `ref` or `out` for. It
/// does not tell two types apart.
#[derive(Clone, Debug)]
pub struct Outs(pub Rc<[Ty]>, pub bool, pub u32);

impl Default for Outs {
    fn default() -> Self {
        Outs(Rc::new([]), false, 0)
    }
}

impl PartialEq for Outs {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// A type as the source says it.
#[derive(Clone, PartialEq, Debug)]
pub(super) enum Ty {
    /// Not worked out. Nothing is said of a value of such a type.
    Unknown,
    Void,
    Null,
    Prim(Prim),
    /// A declared type, with its own type arguments.
    Named(usize, Rc<[Ty]>),
    Ptr(Rc<Ty>),
    Array(Rc<Ty>, u32),
    /// `T[n]`, and `n` where it is known.
    Sized(Rc<Ty>, Option<u32>),
    Nullable(Rc<Ty>),
    Tuple(Rc<[(Option<Rc<str>>, Ty)]>),
    /// (A `ref` or `out` parameter is unknown in `params`.)
    Fn { dlg: bool, ret: Rc<Ty>, params: Rc<[Ty]>, outs: Outs },
    /// A type parameter.
    Param(Rc<str>),
    /// N42: the number given to a `const` parameter (`Matrix<int, 3>`).
    Const(i128),
    /// A type itself, where an expression names one (`Foo.Bar`).
    Meta(Rc<Ty>),
    /// `Event<D>` or `event D`: only what its handlers are is known.
    Event(Rc<Ty>),
}

impl Ty {
    pub fn is_unknown(&self) -> bool {
        match self {
            Ty::Unknown | Ty::Param(_) | Ty::Meta(_) | Ty::Event(_) => true,
            Ty::Named(_, a) => a.iter().any(Ty::is_unknown),
            Ty::Ptr(t) | Ty::Array(t, _) | Ty::Sized(t, _) | Ty::Nullable(t) => t.is_unknown(),
            Ty::Tuple(e) => e.iter().any(|(_, t)| t.is_unknown()),
            Ty::Fn { ret, params, .. } => ret.is_unknown() || params.iter().any(Ty::is_unknown),
            _ => false,
        }
    }

    /// The same, but the code's own type parameters are known.
    pub fn is_open(&self) -> bool {
        match self {
            Ty::Unknown | Ty::Meta(_) | Ty::Event(_) => true,
            Ty::Named(_, a) => a.iter().any(Ty::is_open),
            Ty::Ptr(t) | Ty::Array(t, _) | Ty::Sized(t, _) | Ty::Nullable(t) => t.is_open(),
            Ty::Tuple(e) => e.iter().any(|(_, t)| t.is_open()),
            Ty::Fn { ret, params, .. } => ret.is_open() || params.iter().any(Ty::is_open),
            _ => false,
        }
    }

    /// Whether the type parameter `p` is in it.
    pub fn names(&self, p: &str) -> bool {
        match self {
            Ty::Param(n) => **n == *p,
            Ty::Named(_, a) => a.iter().any(|t| t.names(p)),
            Ty::Ptr(t) | Ty::Array(t, _) | Ty::Sized(t, _) | Ty::Nullable(t) | Ty::Meta(t) | Ty::Event(t) => t.names(p),
            Ty::Tuple(e) => e.iter().any(|(_, t)| t.names(p)),
            Ty::Fn { ret, params, .. } => ret.names(p) || params.iter().any(|t| t.names(p)),
            _ => false,
        }
    }

    pub fn subst(&self, map: &[(&str, Ty)]) -> Ty {
        if map.is_empty() {
            return self.clone();
        }
        let sub = |t: &Rc<Ty>| Rc::new(t.subst(map));
        match self {
            Ty::Param(n) => map.iter().find(|(m, _)| *m == &**n).map_or_else(|| self.clone(), |(_, t)| t.clone()),
            Ty::Named(id, a) => Ty::Named(*id, a.iter().map(|t| t.subst(map)).collect()),
            Ty::Ptr(t) => Ty::Ptr(sub(t)),
            Ty::Event(t) => Ty::Event(sub(t)),
            Ty::Array(t, r) => Ty::Array(sub(t), *r),
            Ty::Sized(t, n) => Ty::Sized(sub(t), *n),
            Ty::Nullable(t) => Ty::Nullable(sub(t)),
            Ty::Tuple(e) => Ty::Tuple(e.iter().map(|(n, t)| (n.clone(), t.subst(map))).collect()),
            Ty::Fn { dlg, ret, params, outs } => {
                let all = |l: &[Ty]| l.iter().map(|t| t.subst(map)).collect();
                Ty::Fn { dlg: *dlg, ret: sub(ret), params: all(params), outs: Outs(all(&outs.0), outs.1, outs.2) }
            }
            _ => self.clone(),
        }
    }
}

pub(super) enum DeclKind<'a> {
    Type(&'a TypeDecl),
    Delegate { dlg: bool, ret: &'a Type, params: &'a [Param] },
    Alias(&'a Type),
}

/// A part of a type: its declaration, or an extension of it.
#[derive(Clone, Copy)]
pub(super) struct Part<'a> {
    pub td: &'a TypeDecl,
    pub file: usize,
}

pub(super) struct Decl<'a> {
    pub name: &'a str,
    pub ns: Rc<str>,
    pub outer: Option<usize>,
    pub file: usize,
    pub kind: DeclKind<'a>,
    pub gps: Vec<&'a str>,
    /// The declaration first, then the extensions.
    pub parts: Vec<Part<'a>>,
}

impl<'a> Decl<'a> {
    pub fn td(&self) -> Option<&'a TypeDecl> {
        match self.kind {
            DeclKind::Type(td) => Some(td),
            _ => None,
        }
    }

    pub fn is(&self, k: TypeKind) -> bool {
        self.td().is_some_and(|t| t.kind == k)
    }

    /// A struct or an enum: its values are copied.
    pub fn is_value(&self) -> bool {
        self.is(TypeKind::Struct) || self.is(TypeKind::Enum)
    }

    pub fn is_ref(&self) -> bool {
        self.is(TypeKind::Class) || self.is(TypeKind::Interface)
    }
}

pub(super) struct File<'a> {
    pub name: &'a str,
    pub src: &'a str,
    pub user: bool,
    /// N42: whose declarations these are (`projects.rs`).
    pub project: u16,
    /// `using Ns;`: the namespace it stands in, and `Ns`.
    usings: Vec<(Rc<str>, String)>,
    /// `using static Type;`
    statics: Vec<&'a Type>,
}

/// Where a type name is written.
#[derive(Clone, Default)]
pub(super) struct Place<'a> {
    pub file: usize,
    /// The type around it.
    pub decl: Option<usize>,
    pub ns: Rc<str>,
    /// The type parameters of the method around it.
    pub gps: Vec<&'a str>,
}

/// What a name stands for as a type.
pub(super) enum Found {
    Ty(Ty),
    /// There may be one, but not one this pass can name.
    Maybe,
    /// No type of the program or of the corlib has that name.
    Nothing,
}

#[derive(Default)]
pub(super) struct Index<'a> {
    pub files: Vec<File<'a>>,
    pub decls: Vec<Decl<'a>>,
    pub by_name: HashMap<&'a str, Vec<usize>>,
    exts: Vec<(Part<'a>, Rc<str>, Option<usize>)>,
    /// N47: the types declared in each of them.
    ext_types: Vec<(usize, usize)>,
    /// The names of extension methods (`this T x`), and of methods that never
/// The cases more than one enum has.
    pub twin_cases: crate::fxmap::HashSet<&'a str>,
    /// come back (`[NoReturn]`).
    pub ext_methods: crate::fxmap::HashSet<&'a str>,
    pub no_return: crate::fxmap::HashSet<&'a str>,
    /// The mixins that end with a `return` of the caller's.
    pub leaving_mixins: crate::fxmap::HashSet<&'a str>,
    /// Methods of the program that lowering could not tell apart: some type has
    /// several of the name whose parameters differ, and are the same numbers
    /// there (`F(int)` beside `F(int64)`, or two enums). By the name and
    /// [`Index::shape`], what the parameters of each are.
    pub same: HashMap<(&'a str, String), Vec<String>>,
    pub same_names: crate::fxmap::HashSet<&'a str>,
    /// N42: the names that a type of the program hides of a base's, or has
    /// beside an interface's own (`int IFace.M()`), and those of them generic
    /// code asks of a type parameter, each with the type it asks them of.
    pub hidden: crate::fxmap::HashSet<&'a str>,
    /// N40: what the type parameters of the method being read are, for a
    /// `decltype(default(T).M())` in what it gives.
    pub bound: std::cell::RefCell<Vec<(&'a str, Ty)>>,
    /// N41: what each `decltype(e)` read so far is, by its file and its place.
    pub decltypes: std::cell::RefCell<HashMap<(u32, u32), Ty>>,
    /// N42: the project of the code that is read: what others declare that it
    /// does not depend on is not there for it.
    pub from: std::cell::Cell<u16>,
    /// N43: what is left of the steps of a constant's calls, and how many of
    /// them are in one another (eval.rs).
    pub steps: std::cell::Cell<u32>,
    pub calls: std::cell::Cell<u32>,
    /// N46: see shared.rs.
    pub(super) shared: super::shared::Shared<'a>,
    /// N48: what an editor asks, where one does (ask/).
    pub(super) log: Option<Box<super::ask::Log>>,
    /// Member positions by name, for each type met.
    members: std::cell::RefCell<HashMap<usize, Rc<HashMap<&'a str, Vec<(usize, usize)>>>>>,
}

/// A member of a type, and the place its types are read in.
#[derive(Clone)]
pub(super) struct Mem<'a> {
    pub m: &'a Member,
    pub owner: usize,
    pub part: Part<'a>,
    /// What the owner's type parameters stand for.
    pub map: Vec<(&'a str, Ty)>,
}

pub(super) fn has(mods: &[(Modifier, Span)], m: Modifier) -> bool {
    mods.iter().any(|(x, _)| *x == m)
}

pub(super) fn attr_named(attrs: &[Attribute], src: &str, name: &str) -> bool {
    attrs.iter().any(|a| {
        let t = a.name.span().text(src);
        let t = t.rsplit('.').next().unwrap_or(t).trim();
        t == name || t.strip_suffix("Attribute") == Some(name)
    })
}

/// The name a member is found under (the indexer: `this`).
pub(super) fn member_name<'a>(m: &'a Member, src: &'a str) -> Option<&'a str> {
    match m {
        Member::Field { name, .. }
        | Member::Method { name, .. }
        | Member::Property { name, .. }
        | Member::EnumCase { name, .. }
        | Member::Mixin { name, .. } => Some(name.text(src)),
        Member::Constructor { .. } => Some("$ctor"),
        _ => None,
    }
}

pub(super) fn modifiers(m: &Member) -> &[(Modifier, Span)] {
    match m {
        Member::Field { modifiers, .. }
        | Member::Method { modifiers, .. }
        | Member::Property { modifiers, .. }
        | Member::Constructor { modifiers, .. }
        | Member::Destructor { modifiers, .. }
        | Member::Mixin { modifiers, .. }
        | Member::TypeAlias { modifiers, .. } => modifiers,
        _ => &[],
    }
}

impl<'a> Index<'a> {
    pub fn add_file(&mut self, name: &'a str, src: &'a str, unit: &'a CompUnit, user: bool, project: u16) {
        let file = self.files.len();
        self.files.push(File { name, src, user, project, usings: Vec::new(), statics: Vec::new() });
        self.items(&unit.items, "", file);
    }

    fn items(&mut self, items: &'a [Item], ns: &str, file: usize) {
        let src = self.files[file].src;
        let mut ns: Rc<str> = ns.into();
        let join = |ns: &str, p: &str| {
            let p: String = p.chars().filter(|c| !c.is_whitespace()).collect();
            if ns.is_empty() { p } else { format!("{ns}.{p}") }
        };
        for it in items {
            match it {
                Item::Namespace { path, body, .. } => {
                    let full = join(&ns, path.span().text(src));
                    self.saw_space(file, path.span(), &full);
                    match body {
                        Some(b) => self.items(b, &full, file),
                        None => ns = full.into(),
                    }
                }
                Item::Type(td) => self.type_decl(td, &ns, None, file),
                Item::Delegate { return_ty, name, generic_params, params, owner, .. } => {
                    let kind = DeclKind::Delegate { dlg: true, ret: return_ty, params };
                    let outer = owner.iter().try_fold(None, |of, o| {
                        let ids = self.by_name.get(o.text(src))?;
                        ids.iter().rev().copied().find(|&i| self.decls[i].outer == of && *self.decls[i].ns == *ns).map(Some)
                    });
                    self.push(name.text(src), &ns, outer.flatten(), file, kind, generic_params);
                }
                Item::TypeAlias { name, generic_params, target, .. } => {
                    self.push(name.text(src), &ns, None, file, DeclKind::Alias(target), generic_params);
                }
                Item::Using { is_static, alias, target, .. } => match alias {
                    Some(a) => self.push(a.text(src), &ns, None, file, DeclKind::Alias(target), &[]),
                    None if *is_static => self.files[file].statics.push(target),
                    None => self.files[file].usings.push((ns.clone(), join("", target.span().text(src)))),
                },
                Item::Error(_) => {}
            }
        }
    }

    fn push(&mut self, name: &'a str, ns: &Rc<str>, outer: Option<usize>, file: usize, kind: DeclKind<'a>, gps: &'a [GenericParam]) {
        let src = self.files[file].src;
        let id = self.decls.len();
        let gps = gps.iter().map(|g| g.name.text(src)).collect();
        let parts = match kind {
            DeclKind::Type(td) => vec![Part { td, file }],
            _ => Vec::new(),
        };
        self.decls.push(Decl { name, ns: ns.clone(), outer, file, kind, gps, parts });
        self.by_name.entry(name).or_default().push(id);
    }

    fn type_decl(&mut self, td: &'a TypeDecl, ns: &Rc<str>, outer: Option<usize>, file: usize) {
        let src = self.files[file].src;
        let part = Part { td, file };
        for m in &td.members {
            if let Member::Mixin { name, body: newbf_parser::MethodBody::Block(b), .. } = m
                && let newbf_parser::Stmt::Block { stmts, .. } = b
                && matches!(stmts.last(), Some(newbf_parser::Stmt::Return { .. }))
            {
                self.leaving_mixins.insert(name.text(src));
            }
            if let Member::Method { attributes, name, params, .. } = m {
                if params.first().is_some_and(|p| {
                    matches!(p.modifier, Some((newbf_parser::ParamModifier::This | newbf_parser::ParamModifier::ThisRef, _)))
                }) {
                    self.ext_methods.insert(name.text(src));
                }
                if attr_named(attributes, src, "NoReturn") {
                    self.no_return.insert(name.text(src));
                }
            }
        }
        let id = if td.kind == TypeKind::Extension {
            // (N47: the types that it declares are the extended type's.)
            let (at, first) = (self.exts.len(), self.decls.len());
            self.exts.push((part, ns.clone(), outer));
            self.nested(td, ns, None, file);
            self.ext_types.extend((first..self.decls.len()).filter(|&i| self.decls[i].outer.is_none()).map(|i| (at, i)));
            return;
        } else {
            let id = self.decls.len();
            self.push(td.name.text(src), ns, outer, file, DeclKind::Type(td), &td.generic_params);
            Some(id)
        };
        self.nested(td, ns, id, file);
    }

    fn nested(&mut self, td: &'a TypeDecl, ns: &Rc<str>, id: Option<usize>, file: usize) {
        let src = self.files[file].src;
        for m in &td.members {
            match m {
                Member::Nested(n) => self.type_decl(n, ns, id, file),
                // (nested_lift.rs has given them names where a program is compiled.)
                Member::Field { ty: Type::Anonymous(n), .. } | Member::Property { ty: Type::Anonymous(n), .. } if self.log.is_some() => self.type_decl(n, ns, id, file),
                Member::TypeAlias { name, generic_params, target, .. } => {
                    self.push(name.text(src), ns, id, file, DeclKind::Alias(target), generic_params);
                }
                // `function int Fn(int x);` is read as a method.
                Member::Method {
                    return_ty: Type::Function { is_delegate: false, return_ty, .. },
                    name,
                    generic_params,
                    params,
                    body: newbf_parser::MethodBody::None,
                    ..
                } => {
                    let kind = DeclKind::Delegate { dlg: false, ret: return_ty, params };
                    self.push(name.text(src), ns, id, file, kind, generic_params);
                }
                _ => {}
            }
        }
    }

    /// Give each extension to the type it extends.
    pub fn finish(&mut self) {
        self.no_return.extend(["FatalError", "NotImplemented", "ThrowUnimplemented"]);
        let types = std::mem::take(&mut self.ext_types);
        for (at, (part, ns, outer)) in std::mem::take(&mut self.exts).into_iter().enumerate() {
            let src = self.files[part.file].src;
            let name = part.td.name.text(src);
            let last = name.rsplit('.').next().unwrap_or(name).trim();
            let last: &str = Prim::of(last).map_or(last, |p| p.struct_name());
            let Some(ids) = self.by_name.get(last) else { continue };
            let all: Vec<usize> = ids
                .iter()
                .copied()
                .filter(|&i| self.decls[i].td().is_some() && self.decls[i].gps.len() == part.td.generic_params.len())
                .collect();
            // (The corlib's extensions are of its own types, and a program's
            // of its own first.)
            let side = |i: usize| self.files[self.decls[i].file].user == self.files[part.file].user;
            let mut all = all;
            if all.iter().any(|&i| side(i)) {
                all.retain(|&i| side(i));
            }
            // Of several types of that name: the one in the same place.
            let here: Vec<usize> =
                all.iter().copied().filter(|&i| self.decls[i].ns == ns && self.decls[i].outer == outer).collect();
            let of = if here.is_empty() { all } else { here };
            if let [i] = of[..] {
                for (_, t) in types.iter().filter(|t| t.0 == at) {
                    self.decls[*t].outer = Some(i);
                }
            }
            for i in of {
                self.decls[i].parts.push(part);
            }
        }
        self.find_shared();
        self.find_same();
        self.find_hidden();
        // (N47: with the enums that an extension has.)
        let mut cases: HashMap<&'a str, usize> = HashMap::default();
        for (i, d) in self.decls.iter().enumerate() {
            for p in &d.parts {
                let src = self.files[p.file].src;
                for m in &p.td.members {
                    if let Member::EnumCase { name, .. } = m
                        && *cases.entry(name.text(src)).or_insert(i) != i
                    {
                        self.twin_cases.insert(name.text(src));
                    }
                }
            }
        }
    }

    fn find_hidden(&mut self) {
        let mut found: Vec<&'a str> = Vec::new();
        for (i, d) in self.decls.iter().enumerate() {
            let Some(td) = d.td() else { continue };
            if !self.files[d.file].user || td.kind == TypeKind::Interface || td.bases.is_empty() && d.parts.len() < 2 {
                continue;
            }
            let base = self.base_class(i);
            for p in &d.parts {
                let src = self.files[p.file].src;
                for m in &p.td.members {
                    let (name, explicit) = match m {
                        Member::Method { name, explicit_iface, .. } | Member::Property { name, explicit_iface, .. } => (name, explicit_iface.is_some()),
                        Member::Field { name, .. } => (name, false),
                        _ => continue,
                    };
                    let n = name.text(src);
                    if !n.starts_with(|c: char| c.is_alphabetic() || c == '_') || n == "this" || found.contains(&n) {
                        continue;
                    }
                    let hides = explicit && self.own(i, &[], n).len() > 1
                        || !has(modifiers(m), Modifier::Override) && base.as_ref().is_some_and(|b| !self.methods(b, n).is_empty());
                    if hides {
                        found.push(n);
                    }
                }
            }
        }
        self.hidden = found.into_iter().collect();
    }

    fn find_same(&mut self) {
        // (What the corlib calls by its name keeps it.)
        let mut kept: crate::fxmap::HashSet<&'a str> = Default::default();
        let mut found: HashMap<(usize, &'a str, String), Vec<String>> = HashMap::default();
        for (i, d) in self.decls.iter().enumerate() {
            for p in &d.parts {
                let (src, user) = (self.files[p.file].src, self.files[p.file].user);
                for m in &p.td.members {
                    let Member::Method { name, params, attributes, explicit_iface, modifiers, .. } = m else { continue };
                    let n = name.text(src);
                    if !user {
                        if p.td.kind == TypeKind::Interface || has(modifiers, Modifier::Virtual) {
                            kept.insert(n);
                        }
                        continue;
                    }
                    if !attributes.is_empty() || explicit_iface.is_some() {
                        kept.insert(n);
                    } else if !params.is_empty()
                        && let Some(told) = self.shape(m, i, *p, false)
                        && let Some(shape) = self.shape(m, i, *p, true)
                    {
                        let all = found.entry((i, n, shape)).or_default();
                        if !all.contains(&told) {
                            all.push(told);
                        }
                    }
                }
            }
        }
        for ((_, n, shape), all) in &found {
            if all.len() > 1 && !kept.contains(n) {
                self.same.insert((n, shape.clone()), Vec::new());
                self.same_names.insert(n);
            }
        }
        for ((_, n, shape), all) in found {
            if let Some(to) = self.same.get_mut(&(n, shape)) {
                to.extend(all);
            }
        }
        for all in self.same.values_mut() {
            all.sort();
            all.dedup();
        }
    }

    /// The parameters of a method of `owner` that is not generic, as the source
    /// has them or (`lowered`) as lowering does. `None`: not known.
    pub fn shape(&self, m: &'a Member, owner: usize, part: Part<'a>, lowered: bool) -> Option<String> {
        let src = self.files[part.file].src;
        let params = match m {
            Member::Method { generic_params, params, name, .. } => {
                if !generic_params.is_empty() || !name.text(src).starts_with(|c: char| c.is_alphabetic() || c == '_') {
                    return None;
                }
                params
            }
            Member::Constructor { generic_params, params, .. } if generic_params.is_empty() => params,
            _ => return None,
        };
        let at = self.place_in(owner, part);
        let mut out = String::new();
        // N42: which of those that take a delegate (or a function) a lambda is
        // for, only this pass can say: each has a name of its own.
        let takes = params.iter().any(|p| matches!(self.ty(&p.ty, &at), Ty::Fn { .. }));
        if takes && lowered && !params.iter().any(|p| matches!(p.modifier, Some((ParamModifier::Params, _)))) {
            return Some("with a delegate".into());
        }
        for p in params {
            match p.modifier {
                Some((ParamModifier::This, _)) if takes => {}
                Some((ParamModifier::This | ParamModifier::ThisRef | ParamModifier::Params, _)) => return None,
                Some((k, _)) => out.push_str(&format!("{k:?} ")),
                None => {}
            }
            self.shape_of(&self.ty(&p.ty, &at), lowered, &mut out)?;
            out.push(',');
        }
        Some(out)
    }

    fn shape_of(&self, t: &Ty, lowered: bool, out: &mut String) -> Option<()> {
        match t {
            Ty::Prim(p) => out.push_str(match p {
                Prim::I64 if lowered => "int",
                Prim::U64 if lowered => "uint",
                Prim::C8 if lowered => "uint8",
                Prim::C16 if lowered => "uint16",
                Prim::C32 if lowered => "uint32",
                p => p.name(),
            }),
            Ty::Named(i, _) if lowered && self.decls[*i].is(TypeKind::Enum) && !self.has_payload(*i) => {
                match self.bases(*i).into_iter().flatten().find(|b| matches!(b, Ty::Prim(_))) {
                    Some(b) => self.shape_of(&b, true, out)?,
                    None => out.push_str(self.enum_width(*i)),
                }
            }
            Ty::Named(i, args) => {
                // (Those two are made of values: see `targs_for` in lower.rs.)
                let inside = lowered && (self.is_corlib(t, "Span") || self.is_corlib(t, "Nullable"));
                out.push_str(&format!("{i}<"));
                for a in args.iter() {
                    self.shape_of(a, inside, out)?;
                    out.push(',');
                }
                out.push('>');
            }
            Ty::Ptr(t) => {
                self.shape_of(t, lowered, out)?;
                out.push('*');
            }
            Ty::Array(t, n) => {
                self.shape_of(t, lowered, out)?;
                out.push_str(&format!("[{n}]"));
            }
            Ty::Sized(t, Some(n)) => {
                self.shape_of(t, lowered, out)?;
                out.push_str(&format!("[:{n}]"));
            }
            Ty::Nullable(t) => {
                self.shape_of(t, lowered, out)?;
                out.push('?');
            }
            Ty::Tuple(e) => {
                out.push('(');
                for (_, t) in e.iter() {
                    self.shape_of(t, lowered, out)?;
                    out.push(',');
                }
                out.push(')');
            }
            // (Lowering knows a delegate by its signature.)
            Ty::Fn { .. } => out.push_str(&self.show(t)),
            Ty::Param(n) => out.push_str(n),
            _ => return None,
        }
        Some(())
    }

    /// The number type of an enum that names none: the smallest for its cases.
    fn enum_width(&self, id: usize) -> &'static str {
        let names = self.decls[id].parts.iter().flat_map(|p| {
            let src = self.src(p.file);
            p.td.members.iter().filter_map(move |m| match m {
                Member::EnumCase { name, .. } => Some(name.text(src)),
                _ => None,
            })
        });
        let all: Vec<i128> = names.filter_map(|n| self.case_number(Some(id), n, 0)).collect();
        let (lo, hi) = (all.iter().copied().min().unwrap_or(0), all.iter().copied().max().unwrap_or(0));
        [Prim::I8, Prim::I16, Prim::I32].into_iter().find(|p| p.holds(lo) && p.holds(hi)).map_or("int", |p| p.name())
    }

    pub fn src(&self, file: usize) -> &'a str {
        self.files[file].src
    }

    pub fn corlib(&self, name: &str) -> Option<usize> {
        self.by_name.get(name)?.iter().copied().find(|&i| !self.files[self.decls[i].file].user && self.decls[i].outer.is_none())
    }

    /// The type whose name is `n` but for capital letters.
    pub fn like_type(&self, n: &str) -> Option<&str> {
        self.decls.iter().map(|d| d.name).find(|d| d.eq_ignore_ascii_case(n) && *d != n)
    }

    /// The member of `t` whose name is `n` but for capital letters.
    pub fn like_member(&self, t: &Ty, n: &str) -> Option<&'a str> {
        let Ty::Named(id, _) = t else { return None };
        self.bases_deep(*id).into_iter().chain([*id]).flat_map(|i| &self.decls[i].parts).find_map(|p| {
            let src = self.src(p.file);
            p.td.members.iter().filter_map(|m| member_name(m, src)).find(|m| m.eq_ignore_ascii_case(n) && *m != n)
        })
    }

    /// Whether anything, a type parameter or a primitive type is called `n`.
    pub fn is_named(&self, n: &str) -> bool {
        self.by_name.contains_key(n) || Prim::of(n).is_some() || self.decls.iter().any(|d| d.gps.contains(&n))
    }

    /// Whether `t` is the corlib's `name`.
    pub fn is_corlib(&self, t: &Ty, name: &str) -> bool {
        matches!(t, Ty::Named(id, _) if self.decls[*id].name == name && !self.files[self.decls[*id].file].user)
    }

    pub fn corlib_ty(&self, name: &str) -> Ty {
        self.corlib(name).map_or(Ty::Unknown, |i| Ty::Named(i, Rc::new([])))
    }

    /// The class `Array`'s members stand for; a value of a declared type.
    pub fn named(&self, id: usize, args: Vec<Ty>) -> Ty {
        Ty::Named(id, args.into())
    }

    /// The type around `id` and `id` itself, inside out.
    pub fn chain(&self, id: Option<usize>) -> impl Iterator<Item = usize> + '_ {
        std::iter::successors(id, |&i| self.decls[i].outer)
    }

    /// N43: the type declared before `id`, with its name and in its place.
    pub fn twin_of(&self, id: usize) -> Option<usize> {
        let d = &self.decls[id];
        self.by_name.get(d.name)?.iter().copied().take_while(|&i| i < id).find(|&i| {
            let o = &self.decls[i];
            o.td().is_some() && self.files[o.file].user && o.ns == d.ns && o.outer == d.outer && o.gps.len() == d.gps.len()
        })
    }

    /// N43: the declaration that `name` with `n` arguments is, at `at`.
    pub fn found(&self, name: &str, n: usize, at: &Place<'a>) -> Option<usize> {
        self.lookup(name, n, at).ok()
    }

    /// The type whose `name` with `n` arguments is meant at `at`.
    fn lookup(&self, name: &str, n: usize, at: &Place<'a>) -> Result<usize, Found> {
        let Some(ids) = self.by_name.get(name) else { return Err(Found::Nothing) };
        let fits = |i: usize| self.decls[i].gps.len() == n;
        for outer in self.chain(at.decl) {
            if self.decls[outer].name == name && (fits(outer) || n == 0) {
                return Ok(outer);
            }
            for b in self.bases_deep(outer) {
                if let Some(&i) = ids.iter().find(|&&i| self.decls[i].outer == Some(b) && (fits(i) || n == 0 && self.is_delegate(i))) {
                    return Ok(i);
                }
            }
        }
        let globals = |i: usize| self.decls[i].outer.is_none_or(|o| self.decls[o].name.starts_with('{'));
        let tops: Vec<usize> = ids.iter().copied().filter(|&i| globals(i) && fits(i)).collect();
        match tops[..] {
            [i] => return Ok(i),
            [] => return self.lifted(name, n).ok_or(Found::Maybe),
            _ => {}
        }
        // Of several, the one in the nearest namespace around.
        let mut ns: &str = &at.ns;
        loop {
            let here: Vec<usize> = tops.iter().copied().filter(|&i| *self.decls[i].ns == *ns).collect();
            match here[..] {
                // N43: (`using Shop;` has a `List` before the corlib's.)
                [i] if !self.files[self.decls[i].file].user => {
                    let mut own = tops.iter().copied().filter(|&o| self.files[self.decls[o].file].user && self.uses(at.file, &at.ns, &self.decls[o].ns));
                    return match (own.next(), own.next()) {
                        (None, _) => Ok(i),
                        (Some(o), None) => Ok(o),
                        _ => Err(Found::Maybe),
                    };
                }
                [i] => return Ok(i),
                [] => {}
                // N43: the program's own, beside one that this corlib keeps
                // in the top level: each means its own.
                _ => {
                    let side = self.files[at.file].user;
                    let own: Vec<usize> = here.into_iter().filter(|&i| self.files[self.decls[i].file].user == side).collect();
                    return if let [i] = own[..] { Ok(i) } else { Err(Found::Maybe) };
                }
            }
            match ns.rfind('.') {
                Some(k) => ns = &ns[..k],
                None if ns.is_empty() => break,
                None => ns = "",
            }
        }
        let here = |ns: &str| ns.is_empty() || at.ns.strip_prefix(ns).is_some_and(|r| r.is_empty() || r.starts_with('.'));
        let usings = &self.files[at.file].usings;
        let used: Vec<usize> =
            tops.into_iter().filter(|&i| usings.iter().any(|(ns, u)| **u == *self.decls[i].ns && here(ns))).collect();
        if let [i] = used[..] { Ok(i) } else { Err(Found::Maybe) }
    }

    /// N41: the namespace of the only type `name` with `n` arguments, when
    /// nothing at `at` lets it be named without it.
    pub fn out_of_sight(&self, name: &str, n: usize, at: &Place<'a>) -> Option<&str> {
        if at.gps.contains(&name) || self.chain(at.decl).any(|i| self.decls[i].gps.contains(&name)) {
            return None;
        }
        let i = self.lookup(name, n, at).ok()?;
        let d = &self.decls[i];
        let ns: &str = &d.ns;
        let of_globals = |o: usize| self.decls[o].name.starts_with('{');
        if ns.is_empty() || ns == "System" || ns.starts_with("System.") || !self.files[d.file].user || !d.outer.is_none_or(of_globals) {
            return None;
        }
        // (`P2.Program`, where `P2` is a namespace before it is that type.)
        let space = |ns: &str| ns == name || ns.strip_prefix(name).is_some_and(|r| r.starts_with('.'));
        if self.decls.iter().any(|d| space(&d.ns)) {
            return None;
        }
        let around = at.ns.strip_prefix(ns).is_some_and(|r| r.is_empty() || r.starts_with('.'));
        let used = self.files[at.file].usings.iter().any(|(o, u)| {
            let here = o.is_empty() || at.ns.strip_prefix(&**o).is_some_and(|r| r.is_empty() || r.starts_with('.'));
            here && (**u == *ns || ns.strip_suffix(&**u).is_some_and(|r| r.ends_with('.')))
        });
        (!around && !used).then_some(ns)
    }

    /// N43: two namespaces of the program that have a type `name`, where `at`
    /// is in neither, and whether `using` names both.
    pub fn one_of_two(&self, name: &str, n: usize, at: &Place<'a>) -> Option<(&str, &str, bool)> {
        if at.gps.contains(&name) || !matches!(self.lookup(name, n, at), Err(Found::Maybe)) {
            return None;
        }
        // (A namespace of that name may be what is meant.)
        if self.decls.iter().any(|d| d.ns.split('.').any(|s| s == name)) {
            return None;
        }
        let all: Vec<usize> = self.by_name.get(name)?.iter().copied().filter(|&i| self.decls[i].gps.len() == n).collect();
        let own = |&i: &usize| {
            let d = &self.decls[i];
            self.files[d.file].user && d.outer.is_none() && !d.ns.is_empty()
        };
        if all.len() < 2 || !all.iter().all(own) || self.chain(at.decl).any(|i| self.decls[i].gps.contains(&name)) {
            return None;
        }
        let used: Vec<usize> = all.iter().copied().filter(|&i| self.uses(at.file, &at.ns, &self.decls[i].ns)).collect();
        let pick = match used.len() {
            0 => &all,
            1 => return None,
            _ => &used,
        };
        let (a, b) = (&*self.decls[pick[0]].ns, &*self.decls[pick[1]].ns);
        (a != b).then_some((a, b, !used.is_empty()))
    }

    /// Whether `using ns;` stands where `at`, a namespace of `file`, sees it.
    pub fn uses(&self, file: usize, at: &str, ns: &str) -> bool {
        let here = |o: &str| o.is_empty() || at.strip_prefix(o).is_some_and(|r| r.is_empty() || r.starts_with('.'));
        self.files[file].usings.iter().any(|(o, u)| u == ns && here(o))
    }

    /// N40: the type `name` nested in a generic type that has that type's
    /// parameters now (nested_lift.rs), and is meant by its name alone.
    fn lifted(&self, name: &str, n: usize) -> Option<usize> {
        let mut of = self.by_name.get(name)?.iter().copied().filter(|&i| {
            let d = &self.decls[i];
            n > 0 && d.gps.len() == n && d.outer.is_some_and(|o| !self.decls[o].gps.is_empty())
        });
        of.next().filter(|_| of.next().is_none())
    }

    /// A delegate has the type parameters of the types it is declared in, and
    /// is named without them there.
    pub(super) fn is_delegate(&self, id: usize) -> bool {
        matches!(self.decls[id].kind, DeclKind::Delegate { .. })
    }

    /// `id` and the classes it derives from.
    pub fn bases_deep(&self, id: usize) -> Vec<usize> {
        let mut out = vec![id];
        let mut at = id;
        while let Some(b) = self.base_class(at) {
            let Ty::Named(b, _) = b else { break };
            if out.contains(&b) || out.len() > 40 {
                break;
            }
            out.push(b);
            at = b;
        }
        out
    }

    pub fn place_of(&self, id: usize) -> Place<'a> {
        let d = &self.decls[id];
        Place { file: d.file, decl: Some(id), ns: d.ns.clone(), gps: Vec::new() }
    }

    /// The place a part's types are read in.
    pub fn place_in(&self, owner: usize, part: Part<'a>) -> Place<'a> {
        let src = self.files[part.file].src;
        Place { file: part.file, gps: part.td.generic_params.iter().map(|g| g.name.text(src)).collect(), ..self.place_of(owner) }
    }

    /// Its base class (or base struct), with its own type parameters in it.
    pub fn base_class(&self, id: usize) -> Option<Ty> {
        // (N43: `class O : O.Inner` asks for itself.)
        thread_local!(static ASKED: std::cell::RefCell<Vec<usize>> = const { std::cell::RefCell::new(Vec::new()) });
        if ASKED.with(|a| a.borrow().contains(&id)) {
            return None;
        }
        ASKED.with(|a| a.borrow_mut().push(id));
        let base = self.base_class_of(id);
        ASKED.with(|a| a.borrow_mut().pop());
        base
    }

    fn base_class_of(&self, id: usize) -> Option<Ty> {
        let td = self.decls[id].td()?;
        let at = Place { decl: self.decls[id].outer, ..self.place_of(id) };
        let at = Place { gps: self.decls[id].gps.clone(), ..at };
        td.bases.iter().find_map(|b| match self.resolve(b, &at) {
            Found::Ty(Ty::Named(i, a)) if !self.decls[i].is(TypeKind::Interface) && self.decls[i].td().is_some() => {
                Some(Ty::Named(i, a))
            }
            _ => None,
        })
    }

    /// Each base written for `id` and its extensions; `None` for one that is
    /// not known.
    pub fn bases(&self, id: usize) -> Vec<Option<Ty>> {
        self.parts_bases(id).map(|b| b.2).collect()
    }

    /// The same, each with how it is written, and the text it is in.
    pub fn parts_bases(&self, id: usize) -> impl Iterator<Item = (&'a str, &'a Type, Option<Ty>)> + '_ {
        let d = &self.decls[id];
        d.parts.iter().flat_map(move |p| {
            let mut at = self.place_in(id, *p);
            at.decl = d.outer;
            at.gps.extend(d.gps.iter().copied());
            let src = self.files[p.file].src;
            p.td.bases.iter().map(move |b| {
                let t = match self.resolve(b, &at) {
                    Found::Ty(t) => Some(t),
                    _ => None,
                };
                (src, b, t)
            })
        })
    }

    pub fn resolve(&self, t: &'a Type, at: &Place<'a>) -> Found {
        let src = self.files[at.file].src;
        let sub = |t: &'a Type| match self.resolve(t, at) {
            Found::Ty(t) => Rc::new(t),
            _ => Rc::new(Ty::Unknown),
        };
        Found::Ty(match t {
            Type::Path { segments, .. } => {
                return match self.path(segments, at) {
                    // N47: `Nullable<T>` is `T?`.
                    Found::Ty(Ty::Named(i, a)) if a.len() == 1 && self.files[at.file].user && self.is_corlib(&Ty::Named(i, a.clone()), "Nullable") => {
                        Found::Ty(if a[0].is_unknown() { Ty::Unknown } else { Ty::Nullable(Rc::new(a[0].clone())) })
                    }
                    Found::Ty(t) => Found::Ty(t),
                    _ if matches!(&segments[..], [s] if s.args.len() == 1 && s.name.text(src) == "Event") => {
                        Found::Ty(Ty::Event(sub(&segments[0].args[0])))
                    }
                    f => f,
                };
            }
            Type::Pointer { inner, .. } => Ty::Ptr(sub(inner)),
            Type::Nullable { inner, .. } => {
                let t = sub(inner);
                // `T?` of a class is the class.
                match &*t {
                    Ty::Unknown => Ty::Unknown,
                    Ty::Named(i, _) if self.decls[*i].is_ref() => (*t).clone(),
                    _ => Ty::Nullable(t),
                }
            }
            Type::Array { inner, rank, .. } => Ty::Array(sub(inner), *rank),
            Type::Sized { .. } => {
                // `int[2][3]` is two `int[3]`, and the parser has the last
                // length outermost.
                let (mut of, mut dims) = (t, Vec::new());
                while let Type::Sized { inner, size, .. } = of {
                    self.saw_const(size, at);
                    dims.push(self.const_int(size, at, &|_| None, 0).and_then(|n| n.try_into().ok()));
                    of = inner;
                }
                return Found::Ty(dims.into_iter().fold((*sub(of)).clone(), |t, n| Ty::Sized(Rc::new(t), n)));
            }
            Type::Tuple { elems, names, .. } => {
                if self.log.is_some() {
                    self.saw_parts(elems.iter().zip(names.iter().copied()), at, true);
                }
                let name = |i: usize| names.get(i).copied().flatten().map(|s| Rc::from(s.text(src)));
                Ty::Tuple(elems.iter().enumerate().map(|(i, e)| (name(i), (*sub(e)).clone())).collect())
            }
            Type::Function { is_delegate, return_ty, params, .. } => Ty::Fn {
                dlg: {
                    if self.log.is_some() {
                        self.saw_parts(params.iter().map(|p| (p, None)), at, false);
                    }
                    *is_delegate
                },
                ret: sub(return_ty),
                // (A `ref` parameter is not told apart here.)
                params: params.iter().map(|p| if self.by_ref(p, src) { Ty::Unknown } else { (*sub(p)).clone() }).collect(),
                outs: Outs(
                    if params.iter().any(|p| self.by_ref(p, src)) { params.iter().map(|p| (*sub(p)).clone()).collect() } else { Rc::new([]) },
                    params.last().is_some_and(|p| src[..p.span().lo as usize].trim_end().ends_with("params")),
                    params.iter().take(32).enumerate().fold(0, |m, (i, p)| {
                        let before = src[..p.span().lo as usize].trim_end();
                        m | u32::from(before.ends_with("ref") || before.ends_with("out")) << i
                    }),
                ),
            },
            Type::Computed { kind: newbf_parser::ComputedKind::Decltype, expr, span } => {
                return match self.decltypes.borrow().get(&(span.file.0, span.lo)) {
                    Some(t) => Found::Ty(t.clone()),
                    None => self.given_by_default(expr, src),
                };
            }
            Type::Anonymous(td) if self.log.is_some() => match self.decls.iter().position(|d| d.parts.iter().any(|p| std::ptr::eq(p.td, &**td))) {
                Some(id) => Ty::Named(id, [].into()),
                None => return Found::Maybe,
            },
            Type::ConstArg { value, .. } => match self.const_int(value, at, &|_| None, 0) {
                _ if self.saw_const(value, at) => return Found::Maybe,
                Some(n) => Ty::Const(n),
                None => return Found::Maybe,
            },
            _ => return Found::Maybe,
        })
    }

    /// N40: `decltype(default(T).M())` where `T` is bound (`Index::bound`).
    fn given_by_default(&self, e: &Expr, src: &str) -> Found {
        let Expr::Call { callee, args, .. } = e else { return Found::Maybe };
        let Expr::Member { base, name, .. } = &**callee else { return Found::Maybe };
        let Expr::Call { callee: d, args: of, .. } = &**base else { return Found::Maybe };
        let ([], [Expr::Ident(p)]) = (&args[..], &of[..]) else { return Found::Maybe };
        if !matches!(&**d, Expr::Ident(s) if s.text(src) == "default") {
            return Found::Maybe;
        }
        let Some(t) = self.bound.borrow().iter().find(|(n, _)| *n == p.text(src)).map(|b| b.1.clone()) else { return Found::Maybe };
        // (Its own type parameters are not those bound here.)
        let others = self.bound.take();
        let found = self.methods(&t, name.text(src)).into_iter().find_map(|m| match m.m {
            Member::Method { params, return_ty, generic_params, explicit_iface: None, .. } if params.is_empty() && generic_params.is_empty() => {
                Some(self.ty(return_ty, &self.place_in(m.owner, m.part)).subst(&m.map))
            }
            _ => None,
        });
        self.bound.replace(others);
        match found {
            Some(t) if !t.is_unknown() => Found::Ty(t),
            _ => Found::Maybe,
        }
    }

    fn by_ref(&self, p: &Type, src: &str) -> bool {
        let s = p.span();
        let before = src.get(..s.lo as usize).unwrap_or("").trim_end();
        ["ref", "out", "mut", "in"].iter().any(|k| before.ends_with(k))
    }

    fn path(&self, segments: &'a [newbf_parser::TypeSeg], at: &Place<'a>) -> Found {
        let src = self.files[at.file].src;
        let args = |s: &'a newbf_parser::TypeSeg| -> Vec<Ty> {
            s.args
                .iter()
                .map(|a| match self.resolve(a, at) {
                    Found::Ty(t) => t,
                    _ => Ty::Unknown,
                })
                .collect()
        };
        let Some(last) = segments.last() else { return Found::Maybe };
        let name = last.name.text(src);
        if self.log.is_some() {
            self.saw_written(segments, &args, at);
        }
        if let [one] = segments {
            if one.args.is_empty() {
                if at.gps.contains(&name) || self.chain(at.decl).any(|i| self.decls[i].gps.contains(&name)) {
                    return Found::Ty(Ty::Param(name.into()));
                }
                if let Some(p) = Prim::of(name) {
                    return Found::Ty(Ty::Prim(p));
                }
                match name {
                    "void" => return Found::Ty(Ty::Void),
                    "Self" => {
                        let Some(id) = at.decl else { return Found::Maybe };
                        if self.decls[id].is(TypeKind::Interface) {
                            return Found::Maybe;
                        }
                        let a = self.decls[id].gps.iter().map(|g| Ty::Param((*g).into())).collect();
                        return Found::Ty(Ty::Named(id, a));
                    }
                    "var" | "let" | "." | "SelfBase" | "SelfOuter" | "decltype" | "comptype" | "const" | "" => {
                        return Found::Maybe;
                    }
                    _ => {}
                }
                if !name.starts_with(|c: char| c.is_alphabetic() || c == '_') {
                    return Found::Maybe;
                }
            }
            return match self.lookup(name, one.args.len(), at) {
                Ok(id) => self.decl_ty(id, args(one)),
                Err(f) => f,
            };
        }
        // `A.B.C`: from the first that is a type, the rest are nested in it;
        // what is before it is a namespace.
        let names: Vec<&str> = segments.iter().map(|s| s.name.text(src)).collect();
        let first = self.in_namespace(&names, &|k| segments[k].args.len(), at).or_else(|| {
            (0..segments.len()).find_map(|k| self.lookup(names[k], segments[k].args.len(), at).ok().map(|i| (k, i)))
        });
        if let Some((k, mut id)) = first {
            let mut ok = true;
            for s in &segments[k + 1..] {
                let n = s.name.text(src);
                let inner = self.by_name.get(n).and_then(|ids| {
                    let of = self.bases_deep(id);
                    ids.iter().copied().find(|&i| {
                        self.decls[i].outer.is_some_and(|o| of.contains(&o))
                            && (self.decls[i].gps.len() == s.args.len() || self.is_delegate(i))
                    })
                });
                match inner {
                    Some(i) => id = i,
                    None => ok = false,
                }
            }
            if ok {
                // (`Box<int>.Seen`)
                if self.is_delegate(id) {
                    return self.decl_ty(id, segments.iter().flat_map(args).collect());
                }
                return self.decl_ty(id, args(last));
            }
        }
        if let Some(id) = self.lifted(name, last.args.len()) {
            return self.decl_ty(id, args(last));
        }
        if self.by_name.contains_key(name) { Found::Maybe } else { Found::Nothing }
    }

    /// The type that `Ns.Sub.Type` begins with, and at which name: one whose
    /// namespace is all that stands before it, from the namespaces around or
    /// from the top.
    pub(super) fn in_namespace(&self, names: &[&str], arity: &dyn Fn(usize) -> usize, at: &Place<'a>) -> Option<(usize, usize)> {
        (1..names.len()).rev().find_map(|k| {
            let ids = self.by_name.get(names[k])?;
            let ns = names[..k].join(".");
            let of = |full: &str| {
                let mut it = ids.iter().copied().filter(|&i| {
                    let d = &self.decls[i];
                    d.outer.is_none() && d.gps.len() == arity(k) && *d.ns == *full
                });
                it.next().filter(|_| it.next().is_none())
            };
            let mut around: &str = &at.ns;
            while !around.is_empty() {
                if let Some(i) = of(&format!("{around}.{ns}")) {
                    return Some((k, i));
                }
                around = around.rfind('.').map_or("", |i| &around[..i]);
            }
            // N43: `System.Pool`, which this corlib keeps in the top level.
            let ours = || {
                let mut it = ids.iter().copied().filter(|&i| {
                    let d = &self.decls[i];
                    d.outer.is_none() && d.gps.len() == arity(k) && !self.files[d.file].user
                });
                it.next().filter(|_| names[0] == "System" && it.next().is_none())
            };
            of(&ns).or_else(ours).map(|i| (k, i))
        })
    }

    /// The type an expression's names `A.B` mean, with the arguments of the
    /// last.
    pub fn generic_here(&self, path: &[&str], args: Vec<Ty>, at: &Place<'a>) -> Option<Ty> {
        let (name, outer) = path.split_last()?;
        let found = |id: usize, args: Vec<Ty>| match self.decl_ty(id, args) {
            Found::Ty(t) => Some(t),
            _ => None,
        };
        if outer.is_empty() {
            return found(self.lookup(name, args.len(), at).ok()?, args);
        }
        // From the first that is a type, the rest are nested in it.
        let arity = |k: usize| if k + 1 == path.len() { args.len() } else { 0 };
        let (k, mut id) = self
            .in_namespace(path, &arity, at)
            .or_else(|| (0..path.len()).find_map(|k| self.lookup(path[k], arity(k), at).ok().map(|i| (k, i))))?;
        for (j, n) in path.iter().enumerate().skip(k + 1) {
            let arity = if j + 1 == path.len() { args.len() } else { 0 };
            let of = self.bases_deep(id);
            id = *self.by_name.get(n)?.iter().find(|&&i| {
                self.decls[i].outer.is_some_and(|o| of.contains(&o)) && self.decls[i].gps.len() == arity
            })?;
        }
        found(id, args)
    }

    /// Whether `t`, or what it derives from, declares a type called `n`.
    pub fn nests(&self, t: &Ty, n: &str) -> bool {
        let Ty::Named(id, _) = t else { return false };
        let of = self.bases_deep(*id);
        self.by_name.get(n).is_some_and(|l| l.iter().any(|&i| self.decls[i].outer.is_some_and(|o| o == *id || of.contains(&o))))
    }

    /// The type a declaration is, with these arguments: an alias is what it
    /// names.
    pub fn decl_ty(&self, id: usize, args: Vec<Ty>) -> Found {
        let d = &self.decls[id];
        let map: Vec<(&str, Ty)> = d.gps.iter().copied().zip(args.iter().cloned()).collect();
        let at = Place { gps: d.gps.clone(), decl: d.outer, ..self.place_of(id) };
        match &d.kind {
            DeclKind::Type(_) => Found::Ty(Ty::Named(id, args.into())),
            DeclKind::Alias(t) => {
                thread_local!(static DEPTH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });
                if DEPTH.get() > 20 {
                    return Found::Maybe;
                }
                DEPTH.set(DEPTH.get() + 1);
                let r = self.resolve(t, &at);
                DEPTH.set(DEPTH.get() - 1);
                match r {
                    Found::Ty(t) => Found::Ty(t.subst(&map)),
                    _ => Found::Maybe,
                }
            }
            DeclKind::Delegate { dlg, ret, params } => {
                let t = |t: &'a Type| match self.resolve(t, &at) {
                    Found::Ty(t) => t.subst(&map),
                    _ => Ty::Unknown,
                };
                let by_ref = |p: &Param| !matches!(p.modifier, None | Some((newbf_parser::ParamModifier::Params, _)));
                Found::Ty(Ty::Fn {
                    dlg: *dlg,
                    ret: Rc::new(t(ret)),
                    params: params.iter().map(|p| if by_ref(p) { Ty::Unknown } else { t(&p.ty) }).collect(),
                    outs: Outs(
                        if params.iter().any(by_ref) { params.iter().map(|p| t(&p.ty)).collect() } else { Rc::new([]) },
                        params.last().is_some_and(|p| matches!(p.modifier, Some((newbf_parser::ParamModifier::Params, _)))),
                        params.iter().take(32).enumerate().fold(0, |m, (i, p)| {
                            m | u32::from(matches!(p.modifier, Some((newbf_parser::ParamModifier::Ref | newbf_parser::ParamModifier::Out, _)))) << i
                        }),
                    ),
                })
            }
        }
    }

    pub fn ty(&self, t: &'a Type, at: &Place<'a>) -> Ty {
        match self.resolve(t, at) {
            Found::Ty(t) => t,
            _ => Ty::Unknown,
        }
    }

    fn own_members(&self, id: usize) -> Rc<HashMap<&'a str, Vec<(usize, usize)>>> {
        if let Some(m) = self.members.borrow().get(&id) {
            return m.clone();
        }
        let mut map: HashMap<&'a str, Vec<(usize, usize)>> = HashMap::default();
        for (pi, p) in self.decls[id].parts.iter().enumerate() {
            let src = self.files[p.file].src;
            let td: &'a TypeDecl = p.td;
            for (mi, m) in td.members.iter().enumerate() {
                if let Some(n) = member_name(m, src) {
                    map.entry(n).or_default().push((pi, mi));
                }
            }
        }
        let map = Rc::new(map);
        self.members.borrow_mut().insert(id, map.clone());
        map
    }

    /// The members called `name` of `id` itself.
    pub fn own(&self, id: usize, args: &[Ty], name: &str) -> Vec<Mem<'a>> {
        let Some(at) = self.own_members(id).get(name).cloned() else { return Vec::new() };
        let d = &self.decls[id];
        let from = self.from.get();
        let mut all: Vec<Mem<'a>> = at.into_iter()
            .filter(|(pi, _)| from == 0 || crate::projects::sees(from, self.files[d.parts[*pi].file].project))
            .map(|(pi, mi)| {
                let part = d.parts[pi];
                let src = self.files[part.file].src;
                let td: &'a TypeDecl = part.td;
                let mut map: Vec<(&'a str, Ty)> = d.gps.iter().copied().zip(args.iter().cloned()).collect();
                if part.td.kind == TypeKind::Extension {
                    map = part.td.generic_params.iter().map(|g| g.name.text(src)).zip(args.iter().cloned()).collect();
                }
                Mem { m: &td.members[mi], owner: id, part, map }
            })
            .collect();
        if from != 0 && all.len() > 1 && self.is_shared(name) {
            self.nearest(&mut all);
        }
        all
    }

    /// N44: the fields of a struct, its bases' first, and whether each has a
    /// value to be given. (An extension's are cleared for it, a union's lie on
    /// one another; `None` for what is no struct or not known.)
    pub fn fields_of(&self, t: &Ty) -> Option<Vec<(&'a str, Ty, bool)>> {
        let (Ty::Named(id, args), true) = (t, !t.is_unknown()) else { return None };
        let d = &self.decls[*id];
        let td = d.td().filter(|td| td.kind == TypeKind::Struct)?;
        let part = *d.parts.first()?;
        let src = self.files[part.file].src;
        if attr_named(&td.attributes, src, "Union") {
            return None;
        }
        let map: Vec<(&str, Ty)> = d.gps.iter().copied().zip(args.iter().cloned()).collect();
        let mut out = match self.base_class(*id) {
            Some(b) => self.fields_of(&b.subst(&map))?,
            None => Vec::new(),
        };
        let at = self.place_in(*id, part);
        for p in &d.parts {
            let ext = p.td.kind == TypeKind::Extension;
            for m in &p.td.members {
                if let Member::Field { modifiers, name, ty, .. } = m
                    && !has(modifiers, Modifier::Static)
                    && !has(modifiers, Modifier::Const)
                {
                    let place = if ext { self.place_in(*id, *p) } else { at.clone() };
                    let ty = self.ty(ty, &place).subst(&map);
                    let holds = !ext
                        && match &ty {
                            Ty::Void | Ty::Unknown | Ty::Sized(..) => false,
                            Ty::Named(i, _) if self.decls[*i].is(TypeKind::Struct) => self.fields_of(&ty).is_none_or(|f| !f.is_empty()),
                            _ => true,
                        };
                    out.push((name.text(self.files[p.file].src), ty, holds));
                }
            }
        }
        Some(out)
    }

    /// `m`, which the type `id` declares.
    pub fn mem_of(&self, m: &'a Member, id: usize) -> Option<Mem<'a>> {
        let part = *self.decls[id].parts.iter().find(|p| p.td.members.iter().any(|x| std::ptr::eq(x, m)))?;
        Some(Mem { m, owner: id, part, map: Vec::new() })
    }

    /// The members called `name` of the first of `t` and its bases that has
    /// any; the second says whether every base is known.
    pub fn members(&self, t: &Ty, name: &str) -> (Vec<Mem<'a>>, bool) {
        let mut known = true;
        let mut at = t.clone();
        for _ in 0..40 {
            let Ty::Named(id, args) = &at else { break };
            let found = self.own(*id, args, name);
            if !found.is_empty() {
                return (found, known);
            }
            if self.bases(*id).iter().any(Option::is_none) {
                known = false;
            }
            let map: Vec<(&str, Ty)> = self.decls[*id].gps.iter().copied().zip(args.iter().cloned()).collect();
            match self.base_class(*id) {
                Some(b) => at = b.subst(&map),
                None => break,
            }
        }
        (Vec::new(), known)
    }

    /// Every method called `name` a value of type `t` has: those of `t`, its
    /// bases, and the interfaces it is declared with.
    /// N44: where what the class or struct `t` itself has of the name is all
    /// an interface's (`void I.F()`): which interface's, and the base that has
    /// another, if one has.
    pub fn own_of_face(&self, t: &Ty, name: &str) -> Option<(String, Option<Ty>)> {
        let mut face = None;
        let mut at = t.clone();
        for _ in 0..40 {
            let Ty::Named(id, args) = &at else { break };
            let found = self.own(*id, args, name);
            if !found.is_empty() {
                let of = |m: &Mem| {
                    let file = &self.files[m.part.file];
                    match m.m {
                        _ if !file.user => None,
                        Member::Method { explicit_iface: Some(f), .. } | Member::Property { explicit_iface: Some(f), .. } => {
                            let f = f.span().text(file.src);
                            Some(f.strip_suffix(name).and_then(|f| f.strip_suffix('.')).unwrap_or(f))
                        }
                        // (A static method copied from an interface.)
                        Member::Method { span, .. } => {
                            let before = file.src[..span.lo as usize].trim_end().strip_suffix("*/")?;
                            before.rsplit_once(crate::iface_ext::COPIED).map(|(_, f)| f).filter(|f| !f.contains("*/"))
                        }
                        _ => None,
                    }
                };
                match found.iter().map(of).collect::<Option<Vec<_>>>() {
                    Some(f) => face = face.or(f.first().map(|f| f.to_string())),
                    None => return face.map(|f| (f, Some(at.clone()))),
                }
            }
            let map: Vec<(&str, Ty)> = self.decls[*id].gps.iter().copied().zip(args.iter().cloned()).collect();
            match self.base_class(*id) {
                Some(b) => at = b.subst(&map),
                None => break,
            }
        }
        face.map(|f| (f, None))
    }

    pub fn methods(&self, t: &Ty, name: &str) -> Vec<Mem<'a>> {
        let mut out: Vec<Mem<'a>> = Vec::new();
        let mut todo = vec![t.clone()];
        let mut seen: Vec<usize> = Vec::new();
        while let Some(t) = todo.pop() {
            let Ty::Named(id, args) = &t else { continue };
            if seen.contains(id) {
                continue;
            }
            seen.push(*id);
            out.extend(self.own(*id, args, name));
            let map: Vec<(&str, Ty)> = self.decls[*id].gps.iter().copied().zip(args.iter().cloned()).collect();
            todo.extend(self.bases(*id).into_iter().flatten().map(|b| b.subst(&map)));
        }
        out
    }

    /// `using static` types of a file.
    pub fn statics(&self, file: usize) -> Vec<Ty> {
        let at = Place { file, ..Place::default() };
        self.files[file].statics.iter().map(|t| self.ty(t, &at)).collect()
    }

    /// What the bare name `n` is at `at`, and whose.
    pub fn members_at(&self, n: &str, at: &Place<'a>) -> Option<(Vec<Mem<'a>>, Ty)> {
        for id in self.chain(at.decl) {
            let args: Vec<Ty> = self.decls[id].gps.iter().map(|g| Ty::Param((*g).into())).collect();
            let t = self.named(id, args);
            let (mut m, _) = self.members(&t, n);
            // (What an interface has of those it is made of.)
            if m.is_empty() && self.log.is_some() && self.decls[id].is(TypeKind::Interface) {
                m = self.methods(&t, n);
            }
            if !m.is_empty() {
                return Some((m, t));
            }
        }
        for id in self.globals() {
            let t = self.named(id, Vec::new());
            let m = self.own(id, &[], n);
            if !m.is_empty() {
                return Some((m, t));
            }
        }
        for t in self.statics(at.file) {
            let (m, _) = self.members(&t, n);
            if !m.is_empty() {
                return Some((m, t));
            }
        }
        None
    }

    pub fn is_case(&self, decl: usize, n: &str) -> bool {
        self.own(decl, &[], n).iter().any(|m| matches!(m.m, Member::EnumCase { .. }))
    }

    /// The number of the case `n` of the enum `decl`.
    pub fn case_number(&self, decl: Option<usize>, n: &str, depth: u32) -> Option<i128> {
        let d = decl?;
        let mut last = None;
        for p in &self.decls[d].parts {
            let src = self.src(p.file);
            for m in &p.td.members {
                let Member::EnumCase { name, value, .. } = m else { continue };
                let here = |t: &str| (t == "_").then_some(last);
                let v = match value {
                    Some(e) => self.const_int(e, &self.place_in(d, *p), &here, depth + 1),
                    None => Some(last.map_or(0, |l| l + 1)),
                };
                if name.text(src) == n {
                    return v;
                }
                last = Some(v?);
            }
        }
        None
    }

    /// The whole number a constant expression is, written at `place`;
    /// `local`: whether a name is a local there, and its number.
    pub fn const_int(&self, e: &'a Expr, place: &Place<'a>, local: &dyn Fn(&str) -> Option<Option<i128>>, depth: u32) -> Option<i128> {
        let text = |s: Span| s.text(self.src(place.file));
        if depth > 30 {
            return None;
        }
        let of = |e: &'a Expr| self.const_int(e, place, local, depth + 1);
        let field = |m: &Mem<'a>| match m.m {
            Member::Field { modifiers, init: Some(i), .. } if has(modifiers, Modifier::Const) => {
                self.const_int(i, &self.place_in(m.owner, m.part), &|_| None, depth + 1)
            }
            Member::EnumCase { name, .. } => self.case_number(Some(m.owner), name.text(self.src(m.part.file)), depth + 1),
            _ => None,
        };
        match e {
            Expr::Int(s) => Some(crate::lower::parse_int(text(*s))),
            Expr::Paren { inner, .. } => of(inner),
            Expr::Char(s) => Some(crate::lower::decode_char_literal(text(*s)) as i128),
            Expr::Cast { ty, operand, .. } => match self.ty(ty, place) {
                Ty::Prim(p) if p.is_int() => match crate::lower::strip_parens(operand) {
                    Expr::Float(s) => Some(crate::lower::parse_float(text(*s)) as i128),
                    _ => of(operand),
                }
                .filter(|n| p.holds(*n)),
                _ if matches!(ty, Type::Var { .. }) => of(operand),
                Ty::Named(i, _) if self.is_typed_prim(i) => of(operand),
                _ => None,
            },
            Expr::SizeOf { ty, kw, .. } => match self.ty(ty, place) {
                Ty::Named(..) if *kw != newbf_parser::PrefixKw::Sizeof => None,
                Ty::Prim(p) => Some(p.size() as i128),
                _ => None,
            },
            Expr::Unary { op: newbf_parser::UnOp::Neg, operand, .. } => of(operand)?.checked_neg(),
            Expr::Unary { op: newbf_parser::UnOp::BitNot, operand, .. } => Some(!of(operand)?),
            // `case Both = .One | .Two;`
            Expr::DotIdent { name, .. } => match local(text(*name)) {
                Some(k) => k,
                None => self.case_number(place.decl, text(*name), depth + 1),
            },
            Expr::Binary { op, lhs, rhs, .. } => {
                let (a, b) = (of(lhs)?, of(rhs)?);
                use newbf_parser::BinOp;
                match op {
                    BinOp::Add => a.checked_add(b),
                    BinOp::Sub => a.checked_sub(b),
                    BinOp::Mul => a.checked_mul(b),
                    BinOp::Div => a.checked_div(b),
                    BinOp::Mod => a.checked_rem(b),
                    BinOp::Shl if (0..64).contains(&b) => a.checked_mul(1 << b),
                    BinOp::Shr if (0..64).contains(&b) => Some(a >> b),
                    BinOp::BitAnd => Some(a & b),
                    BinOp::BitOr => Some(a | b),
                    BinOp::BitXor => Some(a ^ b),
                    _ => None,
                }
            }
            // N43: `Count(3)`, and `cBig ? 8 : 4`.
            Expr::Call { callee, args, .. } => {
                let args = args.iter().map(of).collect::<Option<Vec<_>>>()?;
                self.const_call(callee, &args, place, depth)
            }
            Expr::Ternary { cond, then, els, .. } => match self.truth(cond, place, local, depth + 1)? {
                true => of(then),
                false => of(els),
            },
            Expr::Ident(s) => {
                if let Some(k) = local(text(*s)) {
                    return k;
                }
                field(self.members_at(text(*s), place)?.0.first()?)
            }
            Expr::Member { base, name, .. } if text(*name) == "Underlying" => of(base),
            Expr::Member { base, name, .. } => {
                let mut path = vec![];
                let mut b = &**base;
                while let Expr::Member { base, name, .. } = b {
                    path.push(text(*name));
                    b = base;
                }
                let Expr::Ident(s) = b else { return None };
                path.push(text(*s));
                path.reverse();
                let t = self.generic_here(&path, Vec::new(), place)?;
                field(self.members(&t, text(*name)).0.first()?)
            }
            _ => None,
        }
    }

    /// The `static { … }` blocks of a namespace hold its globals.
    pub fn globals(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.decls.len()).filter(|&i| self.decls[i].name.starts_with('{'))
    }

    /// How a type is written in a message.
    pub fn show(&self, t: &Ty) -> String {
        let list = |a: &[Ty]| a.iter().map(|t| self.show(t)).collect::<Vec<_>>().join(", ");
        match t {
            Ty::Unknown => "?".into(),
            Ty::Void => "void".into(),
            Ty::Null => "null".into(),
            Ty::Prim(p) => p.name().into(),
            Ty::Named(i, a) => {
                let mut n = self.decls[*i].name.to_string();
                for o in self.chain(self.decls[*i].outer) {
                    n = format!("{}.{n}", self.decls[o].name);
                }
                if a.is_empty() { n } else { format!("{n}<{}>", list(a)) }
            }
            Ty::Ptr(t) => format!("{}*", self.show(t)),
            Ty::Array(t, r) => format!("{}[{}]", self.show(t), ",".repeat(*r as usize - 1)),
            Ty::Sized(..) => {
                // (`int[2][3]` is two `int[3]`.)
                let (mut t, mut dims) = (t, String::new());
                while let Ty::Sized(of, n) = t {
                    dims += &n.map_or("[…]".into(), |n| format!("[{n}]"));
                    t = of;
                }
                format!("{}{dims}", self.show(t))
            }
            Ty::Nullable(t) => format!("{}?", self.show(t)),
            Ty::Tuple(e) => format!("({})", e.iter().map(|(_, t)| self.show(t)).collect::<Vec<_>>().join(", ")),
            Ty::Fn { dlg, ret, params, .. } => {
                format!("{} {}({})", if *dlg { "delegate" } else { "function" }, self.show(ret), list(params))
            }
            Ty::Param(n) => n.to_string(),
            Ty::Const(n) => n.to_string(),
            Ty::Meta(t) => self.show(t),
            Ty::Event(t) => format!("Event<{}>", self.show(t)),
        }
    }

    /// Whether a value of `t` is a reference for sure.
    pub fn is_class_like(&self, t: &Ty) -> bool {
        match t {
            Ty::Array(..) => true,
            Ty::Named(id, _) => self.decls[*id].is_ref(),
            _ => false,
        }
    }

    pub fn has_payload(&self, id: usize) -> bool {
        self.decls[id]
            .parts
            .iter()
            .any(|p| p.td.members.iter().any(|m| matches!(m, Member::EnumCase { payload, .. } if !payload.is_empty())))
    }

    /// A type that is a number underneath: an enum without payloads, or
    /// `struct X : int32`.
    pub fn is_typed_prim(&self, id: usize) -> bool {
        let d = &self.decls[id];
        if d.is(TypeKind::Enum) {
            return !self.has_payload(id);
        }
        d.is(TypeKind::Struct)
            && self.bases(id).iter().flatten().any(|b| match b {
                Ty::Prim(_) => true,
                Ty::Named(i, _) => *i != id && self.decls[*i].is(TypeKind::Struct) && self.is_typed_prim(*i),
                _ => false,
            })
    }
}

/// The parts of `A.B.C` where an expression is only names.
pub(super) fn dotted<'a>(e: &Expr, src: &'a str, out: &mut Vec<&'a str>) -> bool {
    match e {
        Expr::Ident(s) => {
            out.push(s.text(src));
            true
        }
        Expr::Member { base, name, conditional: false, .. } => {
            dotted(base, src, out) && {
                out.push(name.text(src));
                true
            }
        }
        _ => false,
    }
}
