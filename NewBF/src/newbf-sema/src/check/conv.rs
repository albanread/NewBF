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
                // (A `function`: a delegate is an object, and no pointer.)
                Ty::Fn { dlg: false, .. } if **inner == Ty::Void => Yes,
                Ty::Prim(_) => No,
                Ty::Sized(..) => Maybe,
                Ty::Named(..) if name(from) == "String" && **inner == Ty::Prim(Prim::C8) => Yes,
                Ty::Named(..) if ops => self.by_operator(v, to, false),
                _ => No,
            },
            Ty::Array(a, _) => match from {
                Ty::Null => Yes,
                Ty::Array(b, _) if a.is_unknown() || b.is_unknown() => Maybe,
                Ty::Array(..) | Ty::Prim(_) | Ty::Ptr(_) | Ty::Fn { .. } => No,
                Ty::Named(..) if ops => self.by_operator(v, to, false),
                Ty::Sized(..) | Ty::Tuple(_) | Ty::Nullable(_) | Ty::Named(..) => No,
                _ => Maybe,
            },
            Ty::Sized(..) => match from {
                Ty::Prim(_) | Ty::Ptr(_) | Ty::Null | Ty::Array(..) | Ty::Nullable(_) | Ty::Fn { .. } => No,
                // (`int[2][3] n = .((1, 2, 3), …)`)
                Ty::Tuple(b) => match to {
                    Ty::Sized(_, Some(n)) if b.len() != *n as usize => No,
                    Ty::Sized(t, _) if b.iter().any(|(_, e)| !e.is_unknown() && self.conv(&Val::of(e.clone()), t, within, ops) == No) => No,
                    _ => Maybe,
                },
                // (A text's characters, in a `char8[3]` alone.)
                _ if v.lit => if matches!(to, Ty::Sized(t, _) if matches!(**t, Ty::Prim(p) if p.is_char()) || t.is_unknown()) { Maybe } else { No },
                Ty::Sized(_, Some(n)) if matches!(to, Ty::Sized(_, Some(m)) if n != m) => No,
                Ty::Named(..) => if ops { self.by_operator(v, to, false) } else { No },
                _ => Maybe,
            },
            Ty::Tuple(a) => match from {
                Ty::Tuple(b) if a.len() != b.len() => No,
                // N45: `(1, "ab")` is no `(int, int)`.
                Ty::Tuple(b) => {
                    let one = |(a, b): (&(_, Ty), &(_, Ty))| self.conv(&Val { constant: true, ..Val::of(b.1.clone()) }, &a.1, within, ops) == No;
                    if a.iter().zip(b.iter()).any(one) { No } else { Maybe }
                }
                Ty::Named(..) if ops => self.by_operator(v, to, false),
                _ => No,
            },
            Ty::Fn { .. } => match from {
                Ty::Prim(_) | Ty::Array(..) | Ty::Tuple(_) => No,
                _ if v.lit => No,
                // A delegate is an object, a `function` a code address; and one is
                // another only where they take and give the same.
                Ty::Fn { .. } if self.apart(from, to) => No,
                Ty::Null | Ty::Fn { .. } => Maybe,
                // (A pointer is one by a cast.)
                Ty::Named(..) if ops => self.by_operator(v, to, false),
                _ => No,
            },
            Ty::Named(id, args) => self.to_named(v, to, *id, args, within, ops),
            _ => Maybe,
        }
    }

    /// N45: whether the types are two for sure.
    pub fn apart(&self, a: &Ty, b: &Ty) -> bool {
        match (a, b) {
            (Ty::Unknown | Ty::Param(_) | Ty::Meta(_) | Ty::Event(_), _) | (_, Ty::Unknown | Ty::Param(_) | Ty::Meta(_) | Ty::Event(_)) => false,
            (Ty::Named(i, x), Ty::Named(j, y)) => i != j || x.iter().zip(y.iter()).any(|(a, b)| self.apart(a, b)),
            (Ty::Ptr(a), Ty::Ptr(b)) | (Ty::Nullable(a), Ty::Nullable(b)) => self.apart(a, b),
            (Ty::Array(a, n), Ty::Array(b, m)) => n != m || self.apart(a, b),
            (Ty::Sized(a, n), Ty::Sized(b, m)) => matches!((n, m), (Some(n), Some(m)) if n != m) || self.apart(a, b),
            (Ty::Tuple(a), Ty::Tuple(b)) => a.len() != b.len() || a.iter().zip(b.iter()).any(|(a, b)| self.apart(&a.1, &b.1)),
            (Ty::Fn { dlg: d, ret: r, params: p, .. }, Ty::Fn { dlg: e, ret: s, params: q, .. }) => {
                // (`function int(A this)` goes to a `function int(B this)`.)
                let this = |k: usize, a: &Ty, b: &Ty| {
                    k == 0 && !d && matches!((a, b), (Ty::Named(i, _), Ty::Named(j, _)) if self.derives(*j, *i) != No)
                };
                d != e || p.len() != q.len() || self.apart(r, s) || p.iter().zip(q.iter()).enumerate().any(|(k, (a, b))| !this(k, a, b) && self.apart(a, b))
            }
            _ => a != b,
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
            // (N46: an interface of upstream's that NewBF has not, as
            // `IHashable`, is no class and no struct.)
            if !sure && !self.decls[b].is(TypeKind::Interface) {
                sure = !self.unsure_base(i);
                if !sure {
                    return Maybe;
                }
            }
        }
        if sure { No } else { Maybe }
    }

    /// N46: whether something it derives from is not known, and may be more
    /// than an interface.
    fn unsure_base(&self, i: usize) -> bool {
        self.parts_bases(i).any(|(src, b, t)| matches!(t, None | Some(Ty::Unknown)) && !is_iface_name(b.span().text(src)))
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
                return if matches!(from, Ty::Named(f, _) if self.derives(*f, id) == No) { No } else { Maybe };
            }
            return if ops { self.by_operator(v, to, false) } else { No };
        }
        if *from == Ty::Null {
            // (`Type` is a class upstream and a struct here; a `StringView`
            // takes the constant `null`.)
            return if d.is_ref() {
                Yes
            } else if corlib && !matches!(&*d.name, "Result" | "Range" | "ClosedRange" | "Index" | "IndexRange") || !ops {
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
        // N45: a `Type` is made by `typeof` and the like only. And a delegate is
        // a `Delegate`, a `function` a `Function`.
        if corlib && d.name == "Type" && !matches!(from, Ty::Named(f, _) if self.derives(*f, id) != No) {
            return No;
        }
        if let Ty::Fn { dlg, .. } = from {
            return if corlib && d.name == if *dlg { "Delegate" } else { "Function" } {
                Maybe
            } else if ops {
                self.by_operator(v, to, false)
            } else {
                No
            };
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
                    if within == Some(id) || v.constant && v.k.is_none() && p.is_int() {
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
            Ty::Array(..) if d.is(TypeKind::Interface) => Maybe,
            // (A pointer to a struct goes in a box as the struct does.)
            Ty::Ptr(of) if d.is(TypeKind::Interface) => match &**of {
                _ if d.name == "IHashable" && !self.files[d.file].user => Yes,
                Ty::Named(f, _) if self.decls[*f].is_value() => self.derives(*f, id),
                of if of.is_unknown() => Maybe,
                _ => No,
            },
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
                if self.unsure_base(*i) {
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

    /// N47: the generic conversion operator that takes `v` to `to` where no
    /// other does (`Rect<T> operator implicit<T2>(Rect<T2> r)`): the type it
    /// is in, and what its type parameters are.
    pub fn generic_conversion(&self, v: &Val, to: &Ty, cast: bool) -> Option<(Ty, Vec<Ty>)> {
        let own = |t: &Ty| matches!(t, Ty::Named(i, _) if self.files[self.decls[*i].file].user);
        if v.ty.is_unknown() || to.is_unknown() || !own(&v.ty) && !own(to) {
            return None;
        }
        for owner in [to, &v.ty] {
            let Ty::Named(i, args) = owner else { continue };
            if !own(owner) {
                continue;
            }
            // (A cast of `struct K : uint64` to what it is underneath, or
            // back, calls no operator: its own is written with that cast.)
            let other = if owner == to { &v.ty } else { to };
            if cast && self.is_typed_prim(*i) && self.bases(*i).iter().flatten().any(|b| b == other) {
                continue;
            }
            let map: Vec<(&str, Ty)> = self.decls[*i].gps.iter().copied().zip(args.iter().cloned()).collect();
            for p in &self.decls[*i].parts {
                let src = self.src(p.file);
                for m in &p.td.members {
                    let Member::Method { modifiers, return_ty, name, generic_params, params, .. } = m else { continue };
                    let ([param], false) = (&params[..], generic_params.is_empty()) else { continue };
                    if !converts_by_name(name.text(src)) || !cast && (has(modifiers, Modifier::Explicit) || name.text(src).contains("explicit")) {
                        continue;
                    }
                    let gps: Vec<&str> = generic_params.iter().map(|g| g.name.text(src)).collect();
                    let mut place = self.place_in(*i, *p);
                    place.gps.extend(gps.iter().copied());
                    let ty = |t| match self.resolve(t, &place) {
                        Found::Ty(t) => t.subst(&map),
                        _ => Ty::Unknown,
                    };
                    let (takes, gives) = (ty(&param.ty), ty(return_ty));
                    let mut bound = Vec::new();
                    super::infer::bind_to(&takes, &v.ty, &gps, &mut bound);
                    super::infer::bind_to(&gives, to, &gps, &mut bound);
                    if takes.subst(&bound) == v.ty
                        && gives.subst(&bound) == *to
                        && let Some(tys) = gps.iter().map(|g| bound.iter().find(|b| b.0 == *g).map(|b| b.1.clone())).collect()
                        && self.by_operator(v, to, cast) != Yes
                    {
                        return Some((owner.clone(), tys));
                    }
                }
            }
        }
        None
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
        if matches!(v.ty, Ty::Prim(_) | Ty::Tuple(_) | Ty::Fn { .. }) && self.is_corlib(to, "Type") {
            return No;
        }
        match (&v.ty, to) {
            (_, Ty::Nullable(t)) if !matches!(v.ty, Ty::Nullable(_) | Ty::Null) => self.casts(v, t),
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
            (Ty::Ptr(_), Ty::Array(..)) => No,
            // N47: a pointer is no object: `Internal.UnsafeCastToObject` is for that.
            (Ty::Ptr(_), Ty::Named(b, _)) if self.decls[*b].td().is_some() && !self.decls[*b].is(TypeKind::Enum) => {
                if self.by_operator(v, to, true) != No { Maybe } else { No }
            }
            // N45: no number is a `bool`, nor a `bool` a number.
            (Ty::Prim(a), Ty::Prim(b)) if (*a == Prim::Bool) != (*b == Prim::Bool) => No,
            (Ty::Prim(_), Ty::Array(..) | Ty::Fn { .. } | Ty::Tuple(_) | Ty::Sized(..)) => No,
            (Ty::Prim(_), Ty::Named(b, _)) if self.decls[*b].is(TypeKind::Interface) => No,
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
            self.unsure_base(i)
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

/// `IName`, as every interface of upstream's is called.
fn is_iface_name(n: &str) -> bool {
    let mut c = n.chars();
    c.next() == Some('I') && c.next().is_some_and(|c| c.is_ascii_uppercase())
}

/// Whether a method called `name` is a conversion operator.
pub(crate) fn converts_by_name(name: &str) -> bool {
    name.strip_prefix("operator").is_some_and(|r| r.trim_start().starts_with(|c: char| c.is_alphabetic() || c == '_' || c == '('))
}
