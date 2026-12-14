//! Whether a value converts to a type without a cast, as upstream decides it
//! (`BfModule::CastToValue`).

use std::rc::Rc;

use newbf_parser::{Member, Modifier, TypeKind};

use super::ty::{Found, Index, Prim, Ty, has};

/// Yes, no, or not known here.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Tri {
    Yes,
    No,
    Maybe,
}

use Tri::{Maybe, No, Yes};

impl Tri {
    fn and(self, o: Tri) -> Tri {
        match (self, o) {
            (No, _) | (_, No) => No,
            (Yes, Yes) => Yes,
            _ => Maybe,
        }
    }
}

/// A value: its type, and what is known of it.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Val {
    pub ty: Ty,
    /// Its value, for an integer constant.
    pub k: Option<i128>,
    /// A constant whose value is not worked out.
    pub constant: bool,
    /// A number written without a type of its own.
    pub untyped: bool,
    /// A string literal.
    pub lit: bool,
}

impl Val {
    pub fn of(ty: Ty) -> Val {
        Val { ty, k: None, constant: false, untyped: false, lit: false }
    }

    pub fn unknown() -> Val {
        Val::of(Ty::Unknown)
    }
}

/// The conversions between primitive types that need no cast.
pub(super) fn prim_widens(from: Prim, to: Prim) -> bool {
    if from == to {
        return true;
    }
    if to.is_char() {
        return from.is_char() && from.size() < to.size();
    }
    if to.is_float() {
        return from.is_int() || (from == Prim::F32 && to == Prim::F64);
    }
    if !to.is_int() || !from.is_int() {
        return false;
    }
    match (from.is_signed(), to.is_signed()) {
        // `int` and `int64` go into one another.
        (true, true) | (false, false) => from.size() <= to.size(),
        (false, true) => from.size() < to.size(),
        (true, false) => false,
    }
}

impl<'a> Index<'a> {
    /// Whether `v` goes into a `to` without a cast. `within` is the type the
    /// code stands in (an enum's own methods take its numbers as they are).
    pub fn converts(&self, v: &Val, to: &Ty, within: Option<usize>) -> Tri {
        self.conv(v, to, within, true)
    }

    fn conv(&self, v: &Val, to: &Ty, within: Option<usize>, ops: bool) -> Tri {
        let from = &v.ty;
        if from == to {
            return Yes;
        }
        match (from, to) {
            (Ty::Unknown | Ty::Param(_) | Ty::Meta(_) | Ty::Event(_), _)
            | (_, Ty::Unknown | Ty::Param(_) | Ty::Meta(_) | Ty::Event(_)) => return Maybe,
            _ => {}
        }
        let name = |t: &Ty| match t {
            Ty::Named(i, _) if self.decls[*i].name.starts_with('{') => "",
            Ty::Named(i, _) => self.decls[*i].name,
            _ => "",
        };
        if self.is_corlib(to, "Object") {
            return if *from == Ty::Void { No } else { Yes };
        }
        if self.is_corlib(to, "IndexRange") && (self.is_corlib(from, "Range") || self.is_corlib(from, "ClosedRange")) {
            return Yes;
        }
        if *from == Ty::Void || *to == Ty::Void {
            // `return Close();` in a method that gives a `Result<void>`.
            return if self.is_corlib(to, "Result") { Maybe } else { No };
        }
        match to {
            Ty::Prim(p) => match from {
                Ty::Prim(f) => {
                    if prim_widens(*f, *p) {
                        return Yes;
                    }
                    if p.is_int() && f.is_int() || p.is_char() && f.is_int() {
                        match v.k {
                            Some(n) if p.holds(n) => return Yes,
                            Some(_) => return No,
                            None if v.constant => return Maybe,
                            None => {}
                        }
                    }
                    No
                }
                Ty::Null => No,
                Ty::Ptr(_) | Ty::Array(..) | Ty::Fn { .. } | Ty::Tuple(_) | Ty::Sized(..) => No,
                // `explicit operator T(Nullable<T>)`
                Ty::Nullable(_) => No,
                Ty::Named(i, _) => {
                    // An enum's number in its own methods.
                    if self.is_typed_prim(*i) && within == Some(*i) {
                        return Maybe;
                    }
                    if ops { self.by_operator(v, to, false) } else { No }
                }
                _ => Maybe,
            },
            Ty::Null => Maybe,
            Ty::Nullable(inner) => match from {
                Ty::Null => Yes,
                Ty::Nullable(f) => self.conv(&Val::of((**f).clone()), inner, within, ops),
                // (A value of a type `T` converts to goes in too.)
                _ => self.conv(v, inner, within, ops),
            },
            Ty::Ptr(inner) => match from {
                Ty::Null => Yes,
                Ty::Ptr(f) => self.ptr_conv(f, inner),
                _ if v.lit => match &**inner {
                    Ty::Prim(Prim::C8) | Ty::Unknown => Yes,
                    _ => No,
                },
                Ty::Fn { .. } if **inner == Ty::Void => Yes,
                Ty::Prim(_) => No,
                Ty::Sized(..) => Maybe,
                Ty::Named(..) if name(from) == "String" && **inner == Ty::Prim(Prim::C8) => Yes,
                Ty::Named(..) if ops => self.by_operator(v, to, false),
                _ => No,
            },
            Ty::Array(a, _) => match from {
                Ty::Null => Yes,
                Ty::Array(b, _) if a.is_unknown() || b.is_unknown() => Maybe,
                Ty::Array(..) | Ty::Prim(_) | Ty::Ptr(_) => No,
                Ty::Named(..) if ops => self.by_operator(v, to, false),
                Ty::Sized(..) | Ty::Tuple(_) | Ty::Nullable(_) | Ty::Named(..) => No,
                _ => Maybe,
            },
            Ty::Sized(..) => match from {
                Ty::Prim(_) | Ty::Ptr(_) => No,
                Ty::Sized(_, Some(n)) if matches!(to, Ty::Sized(_, Some(m)) if n != m) => No,
                _ => Maybe,
            },
            Ty::Tuple(a) => match from {
                Ty::Tuple(b) if a.len() != b.len() => No,
                Ty::Tuple(_) => Maybe,
                Ty::Named(..) if ops => self.by_operator(v, to, false),
                Ty::Named(..) | Ty::Prim(_) | Ty::Ptr(_) | Ty::Array(..) => No,
                _ => Maybe,
            },
            Ty::Fn { .. } => match from {
                Ty::Prim(_) | Ty::Array(..) | Ty::Tuple(_) => No,
                _ if v.lit => No,
                // A delegate is an object, a `function` a code address.
                Ty::Fn { dlg, .. } if matches!(to, Ty::Fn { dlg: d, .. } if d != dlg) => No,
                _ => Maybe,
            },
            Ty::Named(id, args) => self.to_named(v, to, *id, args, within, ops),
            _ => Maybe,
        }
    }

    fn ptr_conv(&self, from: &Ty, to: &Ty) -> Tri {
        if from == to || *to == Ty::Void {
            return Yes;
        }
        if from.is_unknown() || to.is_unknown() {
            return Maybe;
        }
        match (from, to) {
            (Ty::Prim(a), Ty::Prim(b)) if a.is_int() && b.is_int() && a.size() == b.size() && a.is_signed() == b.is_signed() => {
                Yes
            }
            (Ty::Sized(a, n), Ty::Sized(b, m)) => match (n, m) {
                (Some(n), Some(m)) if n != m => No,
                _ if a == b => Maybe,
                _ => self.ptr_conv(a, b),
            },
            (Ty::Sized(a, _), _) => self.ptr_conv(a, to),
            (Ty::Named(a, _), Ty::Named(b, _)) if self.derives(*a, *b) == Yes => Yes,
            (Ty::Tuple(a), Ty::Tuple(b)) => {
                let each = |(a, b): (&(_, Ty), &(_, Ty))| self.converts(&Val::of(a.1.clone()), &b.1, None) == No;
                if a.len() != b.len() || a.iter().zip(b.iter()).any(each) { No } else { Maybe }
            }
            (Ty::Tuple(_), Ty::Prim(_)) | (Ty::Prim(_), Ty::Tuple(_)) => No,
            (Ty::Tuple(_), _) | (_, Ty::Tuple(_)) => Maybe,
            // (How a function's `ref` parameters are written is not kept.)
            (Ty::Fn { .. }, _) | (_, Ty::Fn { .. }) => Maybe,
            _ => No,
        }
    }

    /// Whether the type `a` is `b`, derives from it or implements it.
    pub fn derives(&self, a: usize, b: usize) -> Tri {
        let mut seen = Vec::new();
        let mut todo = vec![a];
        let mut sure = true;
        while let Some(i) = todo.pop() {
            if i == b {
                return Yes;
            }
            if seen.contains(&i) {
                continue;
            }
            seen.push(i);
            for base in self.bases(i) {
                match base {
                    Some(Ty::Named(j, _)) => todo.push(j),
                    Some(Ty::Prim(_)) => {}
                    _ => sure = false,
                }
            }
        }
        if sure { No } else { Maybe }
    }

    /// N43: whether `t`, which is or derives from a `b`, is only a `b` of
    /// other arguments than `args` (a `Box<float>` is no `IFace<int>`).
    pub fn of_others(&self, t: &Ty, b: usize, args: &[Ty]) -> bool {
        if args.is_empty() || !args.iter().all(is_plain) {
            return false;
        }
        let (mut todo, mut seen, mut other) = (vec![t.clone()], Vec::new(), false);
        while let Some(t) = todo.pop() {
            let Ty::Named(i, a) = &t else { continue };
            if *i == b {
                if **a == *args || !a.iter().all(is_plain) || a.len() != args.len() {
                    return false;
                }
                other = true;
                continue;
            }
            if seen.contains(&t) || seen.len() > 60 {
                continue;
            }
            let d = &self.decls[*i];
            for p in &d.parts {
                let mut at = self.place_in(*i, *p);
                let src = self.src(p.file);
                at.decl = d.outer;
                let names = p.td.generic_params.iter().map(|g| g.name.text(src));
                let map: Vec<(&str, Ty)> = names.chain(d.gps.iter().copied()).zip(a.iter().chain(a.iter()).cloned()).collect();
                at.gps.extend(d.gps.iter().copied());
                for base in &p.td.bases {
                    match self.resolve(base, &at) {
                        Found::Ty(t) => todo.push(t.subst(&map)),
                        _ => return false,
                    }
                }
            }
            seen.push(t);
        }
        other
    }

    /// N44: whether the struct of the number `p` may list the interface `id`.
    /// (The program's extensions of `Int` may be read as `Int64`'s.)
    pub fn number_lists(&self, p: Prim, id: usize, args: &[Ty]) -> bool {
        let also = match p {
            Prim::Int => "Int",
            Prim::UInt => "UInt",
            _ => p.struct_name(),
        };
        [p.struct_name(), also].iter().any(|n| match self.corlib_ty(n) {
            t @ Ty::Named(f, _) => self.derives(f, id) != No && !self.of_others(&t, id, args),
            _ => true,
        })
    }

    fn to_named(&self, v: &Val, to: &Ty, id: usize, args: &Rc<[Ty]>, within: Option<usize>, ops: bool) -> Tri {
        let d = &self.decls[id];
        let corlib = !self.files[d.file].user;
        let from = &v.ty;
        // What `{}` prints is wrapped by the compiler.
        if corlib && d.name == "FormatArg" {
            return Yes;
        }
        if v.lit {
            if corlib && matches!(d.name, "String" | "StringView") {
                return Yes;
            }
            if d.is(TypeKind::Interface) {
                return Maybe;
            }
            return if ops { self.by_operator(v, to, false) } else { No };
        }
        if *from == Ty::Null {
            // (`Type` is a class upstream and a struct here; a `StringView`
            // takes the constant `null`.)
            return if d.is_ref() {
                Yes
            } else if corlib || !ops {
                Maybe
            } else {
                self.by_operator(v, to, false)
            };
        }
        if corlib
            && d.name == "Index"
            && let Ty::Named(f, _) = from
            && *f != id
            && !self.is_typed_prim(*f)
        {
            return No;
        }
        // N44: a number, as what its struct lists.
        if let Ty::Prim(p) = from
            && d.is(TypeKind::Interface)
            && (!corlib || d.name == "IEquatable")
            && !self.number_lists(*p, id, args)
        {
            return No;
        }
        // The types the corlib builds in.
        if corlib
            && matches!(d.name, "Object" | "ValueType" | "Enum" | "Type" | "Function" | "Delegate" | "Array" | "Event" | "Multicast" | "Index")
        {
            return Maybe;
        }
        if corlib && matches!(d.name, "StringView" | "Span" | "OptSpan") {
            let sv = |t: &Ty| self.is_corlib(t, "String") || self.is_corlib(t, "StringView");
            if sv(from) {
                let chars = d.name == "StringView" || args.first().is_none_or(|a| a.is_unknown() || *a == Ty::Prim(Prim::C8));
                return if chars { Yes } else { No };
            }
            if let Ty::Array(of, _) | Ty::Sized(of, _) = from
                && d.name != "StringView"
            {
                // N41: of its own elements, and of no others.
                let other = args.first().is_some_and(|a| !a.is_unknown() && !of.is_unknown() && *a != **of);
                return if other { No } else { Maybe };
            }
        }
        match from {
            Ty::Named(f, fargs) => {
                if *f == id {
                    // The same generic type of other arguments.
                    let same = fargs.len() == args.len()
                        && fargs.iter().zip(args.iter()).all(|(a, b)| a == b || a.is_unknown() || b.is_unknown());
                    if same {
                        return Maybe;
                    }
                    return if ops { self.by_operator(v, to, false) } else { No };
                }
                let fd = &self.decls[*f];
                // One `Result` of another, without its error.
                if corlib && d.name == "Result" && fd.name == "Result" {
                    return Maybe;
                }
                let derives = self.derives(*f, id);
                if derives == Yes {
                    if d.is(TypeKind::Interface) && self.of_others(from, id, args) {
                        return if ops { self.by_operator(v, to, false) } else { No };
                    }
                    return Yes;
                }
                // (An interface implemented by what the compiler writes.)
                if d.is(TypeKind::Interface) && (corlib || fd.is_value()) && derives != No {
                    return Maybe;
                }
                // Both of one number underneath, in the type's own code.
                if within == Some(id) && self.is_typed_prim(id) && self.is_typed_prim(*f) {
                    return Maybe;
                }
                derives_or(derives, if ops { self.by_operator(v, to, false) } else { No })
            }
            Ty::Prim(p) => {
                if self.is_typed_prim(id) {
                    if within == Some(id) || v.constant && v.k.is_none() {
                        return Maybe;
                    }
                    if (p.is_int() || p.is_char()) && v.k == Some(0) {
                        return Yes;
                    }
                }
                if d.is(TypeKind::Interface) {
                    return Maybe;
                }
                if ops { self.by_operator(v, to, false) } else { No }
            }
            Ty::Array(..) if d.name == "IEnumerator" && !self.files[d.file].user => No,
            // (N44: no array is one of a program's; the corlib's arrays list some.)
            Ty::Array(..) if d.is(TypeKind::Interface) && self.files[d.file].user => No,
            Ty::Array(..) | Ty::Ptr(_) if d.is(TypeKind::Interface) => Maybe,
            Ty::Array(..) | Ty::Ptr(_) | Ty::Tuple(_) | Ty::Nullable(_) | Ty::Sized(..) => {
                if ops { self.by_operator(v, to, false) } else { No }
            }
            _ => Maybe,
        }
    }

    /// A conversion operator of either type, or of a type they derive from.
    /// Whether it is an operator for sure that makes a `to` of `v`.
    pub fn converted_by(&self, v: &Val, to: &Ty) -> bool {
        self.by_operator(v, to, false) == Yes
    }

    fn by_operator(&self, v: &Val, to: &Ty, cast: bool) -> Tri {
        let mut best = No;
        for owner in [&v.ty, to] {
            let Ty::Named(id, _) = owner else { continue };
            let mut at = owner.clone();
            for _ in 0..20 {
                let Ty::Named(i, args) = &at else { break };
                let map: Vec<(&str, Ty)> = self.decls[*i].gps.iter().copied().zip(args.iter().cloned()).collect();
                for p in &self.decls[*i].parts {
                    let src = self.src(p.file);
                    for m in &p.td.members {
                        let Member::Method { modifiers, return_ty, name, generic_params, params, .. } = m else { continue };
                        let Some(rest) = name.text(src).strip_prefix("operator") else { continue };
                        if !rest.trim_start().starts_with(|c: char| c.is_alphabetic() || c == '_' || c == '(')
                            || !cast && (has(modifiers, Modifier::Explicit) || rest.contains("explicit"))
                        {
                            continue;
                        }
                        if !generic_params.is_empty() || params.len() > 1 {
                            return Maybe;
                        }
                        let place = self.place_in(*i, *p);
                        let ty = |t| match self.resolve(t, &place) {
                            Found::Ty(t) => t.subst(&map),
                            _ => Ty::Unknown,
                        };
                        let takes = match params.first() {
                            Some(p) => self.conv(v, &ty(&p.ty), None, false),
                            None => Maybe,
                        };
                        let ret = ty(return_ty);
                        // (A cast of what it gives: between numbers, enums and pointers.)
                        let plain = |t: &Ty| !matches!(t, Ty::Named(i, _) if self.decls[*i].is(TypeKind::Class));
                        let gives = match self.conv(&Val::of(ret.clone()), to, None, false) {
                            No if cast && plain(&ret) && plain(to) && !matches!((&ret, to), (Ty::Named(..), Ty::Prim(_)) if self.is_corlib(&ret, "Span") || self.is_corlib(&ret, "StringView")) => Maybe,
                            g => g,
                        };
                        match takes.and(gives) {
                            Yes => return Yes,
                            Maybe => best = Maybe,
                            No => {}
                        }
                    }
                }
                if self.bases(*i).iter().any(Option::is_none) {
                    best = Maybe;
                }
                match self.base_class(*i) {
                    Some(b) if b != at => at = b.subst(&map),
                    _ => break,
                }
            }
            let _ = id;
        }
        best
    }

    /// Whether a cast `(to)v` can be right: not between two classes neither
    /// of which derives from the other.
    pub fn casts(&self, v: &Val, to: &Ty) -> Tri {
        if self.converts(v, to, None) != No {
            return Yes;
        }
        if self.is_corlib(&v.ty, "Object") {
            return Maybe;
        }
        match (&v.ty, to) {
            (Ty::Named(a, _), Ty::Named(b, _)) => {
                let (da, db) = (&self.decls[*a], &self.decls[*b]);
                if !da.is(TypeKind::Class) || !db.is(TypeKind::Class) {
                    // A class is not a struct.
                    if da.is(TypeKind::Class) && db.is_value() && (!v.lit || db.is(TypeKind::Enum) && self.files[db.file].user) {
                        return if self.by_operator(v, to, true) != No { Maybe } else { No };
                    }
                    return Maybe;
                }
                if a == b || self.derives(*b, *a) != No || self.by_operator(v, to, true) != No {
                    return Maybe;
                }
                No
            }
            (Ty::Named(..), Ty::Array(..) | Ty::Ptr(_)) if self.is_corlib(&v.ty, "String") && !v.lit && !matches!(to, Ty::Ptr(_)) => {
                if self.by_operator(v, to, true) != No { Maybe } else { No }
            }
            (Ty::Named(a, _), Ty::Prim(_)) if self.decls[*a].is(TypeKind::Class) => {
                if self.by_operator(v, to, true) != No { Maybe } else { No }
            }
            (Ty::Tuple(_), Ty::Prim(_) | Ty::Ptr(_) | Ty::Array(..)) => No,
            (Ty::Tuple(_), Ty::Named(b, _)) if self.decls[*b].is(TypeKind::Class) && !self.is_corlib(to, "Object") => {
                if self.by_operator(v, to, true) != No { Maybe } else { No }
            }
            (Ty::Prim(_), Ty::Named(b, _)) if self.decls[*b].is(TypeKind::Class) => {
                if self.by_operator(v, to, true) != No { Maybe } else { No }
            }
            _ => Maybe,
        }
    }

    pub fn has_conversions(&self, id: usize) -> bool {
        self.bases_deep(id).into_iter().any(|i| {
            self.bases(i).iter().any(Option::is_none)
                || self.decls[i].parts.iter().any(|p| {
                    let src = self.src(p.file);
                    p.td.members.iter().any(|m| {
                        matches!(m, Member::Method { name, .. }
                            if name.text(src).strip_prefix("operator").is_some_and(|r| r.trim_start().starts_with(|c: char| c.is_alphabetic() || c == '(')))
                    })
                })
        })
    }
}

/// Whether nothing in `t` is unknown or a type parameter.
fn is_plain(t: &Ty) -> bool {
    match t {
        Ty::Prim(_) => true,
        Ty::Named(_, a) => a.iter().all(is_plain),
        Ty::Array(of, _) | Ty::Ptr(of) | Ty::Nullable(of) => is_plain(of),
        _ => false,
    }
}

fn derives_or(d: Tri, o: Tri) -> Tri {
    match (d, o) {
        (Yes, _) | (_, Yes) => Yes,
        (No, No) => No,
        _ => Maybe,
    }
}
