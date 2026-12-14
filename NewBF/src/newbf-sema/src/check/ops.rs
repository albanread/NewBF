//! The type of a binary operation, as upstream's `PerformBinaryOperation`
//! gives it.

use newbf_parser::{BinOp, Member};

use super::conv::{Tri, Val};
use super::ty::{Found, Index, Prim, Ty};

fn arithmetic(op: BinOp) -> bool {
    matches!(
        op,
        BinOp::Mul
            | BinOp::Div
            | BinOp::Mod
            | BinOp::Add
            | BinOp::Sub
            | BinOp::Shl
            | BinOp::Shr
            | BinOp::BitAnd
            | BinOp::BitOr
            | BinOp::BitXor
    )
}

fn fold(op: BinOp, a: i128, b: i128) -> Option<i128> {
    Some(match op {
        BinOp::Add => a.checked_add(b)?,
        BinOp::Sub => a.checked_sub(b)?,
        BinOp::Mul => a.checked_mul(b)?,
        BinOp::Div => a.checked_div(b)?,
        BinOp::Mod => a.checked_rem(b)?,
        BinOp::BitAnd => a & b,
        BinOp::BitOr => a | b,
        BinOp::BitXor => a ^ b,
        BinOp::Shl if (0..64).contains(&b) => a.checked_mul(1i128 << b)?,
        BinOp::Shr if (0..64).contains(&b) => a >> b,
        _ => return None,
    })
}

/// N44: what the right side of `l op r` is wanted as, where the whole is
/// wanted as `want`: what the left one is, or `want` where that is wider
/// (upstream's `rightWantType`).
pub fn right_want(op: BinOp, l: &Val, want: &Ty) -> Ty {
    let Ty::Prim(a) = l.ty else { return want.clone() };
    match want {
        _ if matches!(op, BinOp::Shl | BinOp::Shr) => Ty::Unknown,
        _ if l.untyped && !matches!(want, Ty::Prim(w) if l.k.is_some_and(|k| w.is_int() && w.holds(k))) => Ty::Unknown,
        _ if l.untyped => want.clone(),
        Ty::Prim(w) if w.is_int() && a.is_int() && w.size() > a.size() && matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul) => want.clone(),
        _ => l.ty.clone(),
    }
}

/// What an operator can do with a type that has none of its own.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Object,
    Struct,
    Pointer,
    Bool,
    Whole,
    Real,
}

impl<'a> Index<'a> {
    /// `a op b` of two constants.
    pub fn folded(&self, op: BinOp, a: Option<i128>, b: Option<i128>) -> Option<i128> {
        fold(op, a?, b?)
    }

    /// `l op r`, where a value of type `want` is expected.
    pub fn binary(&self, op: BinOp, l: &Val, r: &Val, want: &Ty, within: Option<usize>) -> Val {
        if let Some(t) = self.by_symbol(op, l, r) {
            return Val::of(t);
        }
        if !arithmetic(op) {
            return Val::unknown();
        }
        let shift = matches!(op, BinOp::Shl | BinOp::Shr);
        match (&l.ty, &r.ty) {
            (Ty::Prim(a), Ty::Prim(b)) => {
                let constant = (l.constant || l.k.is_some()) && (r.constant || r.k.is_some());
                let k = match (l.k, r.k) {
                    (Some(a), Some(b)) => fold(op, a, b),
                    _ => None,
                };
                let ty = self.prims(op, l, *a, r, *b, want, within);
                let constant = constant && k.is_none();
                Val { ty, k, constant, untyped: l.untyped && r.untyped, lit: false }
            }
            (Ty::Ptr(_), Ty::Ptr(_)) if op == BinOp::Sub => Val::of(Ty::Prim(Prim::Int)),
            (Ty::Ptr(_), Ty::Prim(b)) if b.is_int() && matches!(op, BinOp::Add | BinOp::Sub) => Val::of(l.ty.clone()),
            (Ty::Prim(a), Ty::Ptr(_)) if a.is_int() && op == BinOp::Add => Val::of(r.ty.clone()),
            (Ty::Named(a, _), Ty::Named(b, _)) if a == b && self.is_typed_prim(*a) && op != BinOp::Sub => l.clone().plain(),
            (Ty::Named(a, _), Ty::Prim(b))
                if self.is_typed_prim(*a) && b.is_int() && (matches!(op, BinOp::Add | BinOp::Sub) || shift) =>
            {
                Val::of(l.ty.clone())
            }
            _ if l.lit && r.lit && op == BinOp::Add => l.clone(),
            _ => Val::unknown(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn prims(&self, op: BinOp, l: &Val, a: Prim, r: &Val, b: Prim, want: &Ty, within: Option<usize>) -> Ty {
        if matches!(op, BinOp::Shl | BinOp::Shr) {
            // (A number alone is shifted as what is wanted.)
            return match want {
                Ty::Prim(w) if l.untyped && r.k.is_none() && w.is_int() && l.k.is_some_and(|k| w.holds(k)) => want.clone(),
                _ => l.ty.clone(),
            };
        }
        // N44: a whole number alone is of the type that it is wanted as, and
        // else of the other's, before all else (`FixIntUnknown`).
        let alone = |v: &Val, of: Prim| v.untyped && of.is_int() && v.k.is_some_and(|k| of.holds(k));
        let (mut a, mut b) = (a, b);
        let mut open = (l.untyped, r.untyped);
        let number = open.1;
        if l.untyped != r.untyped {
            if let Ty::Prim(w) = want
                && alone(l, *w)
            {
                (a, open.0) = (*w, false);
            }
            if let Ty::Prim(w) = right_want(op, l, want)
                && alone(r, w)
            {
                (b, open.1) = (w, false);
            }
            if open.0 && !open.1 && alone(l, b) {
                (a, open.0) = (b, false);
            } else if open.1 && !open.0 && alone(r, a) {
                (b, open.1) = (a, false);
            }
        }
        let typed = |v: &Val, p: Prim, open: bool| if v.untyped && !open { Val { ty: Ty::Prim(p), untyped: false, ..v.clone() } } else { v.clone() };
        let (l, r) = (&typed(l, a, open.0), &typed(r, b, open.1));
        if a != b
            && let Ty::Prim(w) = want
            && (w.is_int() || w.is_float())
            && self.converts(l, want, within) == Tri::Yes
            && self.converts(r, want, within) == Tri::Yes
        {
            return want.clone();
        }
        if a == b {
            if a == Prim::Bool {
                return if matches!(op, BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor) { l.ty.clone() } else { Ty::Unknown };
            }
            if op == BinOp::Sub && !a.is_signed() {
                if l.untyped && r.untyped {
                    return l.ty.clone();
                }
                let signed_wanted = match want {
                    Ty::Prim(w) => w.is_signed() || a.is_char(),
                    // (Nothing is wanted.)
                    Ty::Void => true,
                    // (Where an `Object` is wanted upstream has a `uint8` of
                    // `u - 1`.)
                    _ if number => return l.ty.clone(),
                    // (What was expected is not always known here.)
                    _ => return Ty::Unknown,
                };
                if signed_wanted {
                    return Ty::Prim(match (a.size(), a.is_char()) {
                        (4, true) => Prim::I32,
                        (1, _) => Prim::I16,
                        (2, _) => Prim::I32,
                        (4, _) => Prim::I64,
                        _ => return l.ty.clone(),
                    });
                }
            }
            return if a.is_char() && !matches!(op, BinOp::BitAnd | BinOp::BitOr) { Ty::Unknown } else { l.ty.clone() };
        }
        if a == Prim::Bool || b == Prim::Bool {
            return Ty::Unknown;
        }
        // N41: a character and a number are a character, on either side.
        if a.is_char() != b.is_char() && (a.is_int() || b.is_int()) && matches!(op, BinOp::Add | BinOp::Sub) {
            return if a.is_char() { l.ty.clone() } else { r.ty.clone() };
        }
        if a.is_char() || b.is_char() {
            return if a.is_char() && b.is_char() && op == BinOp::Sub { Ty::Prim(Prim::I32) } else { Ty::Unknown };
        }
        let is_const = |v: &Val| v.k.is_some() || v.constant;
        // (A number alone takes the other's type, before all else.)
        if l.untyped && !r.untyped {
            match self.converts(l, &r.ty, within) {
                Tri::Yes => return r.ty.clone(),
                Tri::Maybe => return Ty::Unknown,
                Tri::No => {}
            }
        }
        if is_const(r) {
            match self.converts(r, &l.ty, within) {
                Tri::Yes => return l.ty.clone(),
                Tri::Maybe => return Ty::Unknown,
                Tri::No => {}
            }
        }
        // The larger of the two, a fraction before a whole number.
        let rank = |p: Prim| p.size() + if p.is_float() { 16 } else { 0 };
        let (ty, other) = if rank(b) > rank(a) { (b, a) } else { (a, b) };
        if super::conv::prim_widens(other, ty) { Ty::Prim(ty) } else { Ty::Unknown }
    }

    /// The result of the operators `op` of the two types, where they all give
    /// the same; `None` when neither has one.
    /// N43: whether no `l op r` can be, whatever the values are: upstream's
    /// `PerformBinaryOperation`, where it fails for the types alone.
    /// N44: whether `l op r` mixes numbers with and without a sign, or a
    /// character and such a number, in a way that upstream has no operator
    /// for, where `want` is wanted (`Ty::Void`: nothing is).
    pub fn signs_clash(&self, op: BinOp, l: &Val, r: &Val, want: &Ty, within: Option<usize>) -> bool {
        let (Ty::Prim(a), Ty::Prim(b)) = (&l.ty, &r.ty) else { return false };
        let (mut a, mut b) = (*a, *b);
        let whole = |p: Prim| p.is_int() || p.is_char();
        if !whole(a) || !whole(b) || matches!(op, BinOp::Shl | BinOp::Shr) || l.untyped && r.untyped {
            return false;
        }
        // (A constant is taken as what it fits in; a character one is not
        // worked out here.)
        let fits = |v: &Val, of: Prim| match v.k {
            Some(k) => of.holds(k) || of.is_char() && k >= 0,
            None => v.constant,
        };
        if l.untyped && fits(l, b) || r.untyped && fits(r, a) {
            return false;
        }
        if l.untyped {
            a = Prim::Int;
        }
        if r.untyped {
            b = Prim::Int;
        }
        if a == b || a.size() == b.size() && a.is_signed() == b.is_signed() && a.is_char() == b.is_char() {
            return false;
        }
        match want {
            Ty::Void => {}
            Ty::Prim(_) => {
                if [l, r].iter().all(|v| self.converts(v, want, within) != Tri::No) {
                    return false;
                }
            }
            // (Not known: only a fraction has room for both.)
            _ if a.size().max(b.size()) == 8 => {}
            _ => return false,
        }
        let equality = matches!(op, BinOp::Eq | BinOp::Ne);
        if fits(r, a) && (r.k.is_some() || r.constant) || equality && (fits(l, b) && (l.k.is_some() || l.constant)) {
            return false;
        }
        let rank = |p: Prim| p.size() + if p.is_char() { 256 } else { 0 };
        let (of, other) = if rank(b) > rank(a) || rank(b) == rank(a) && !b.is_signed() { (b, a) } else { (a, b) };
        if of.is_char() && other.is_int() && matches!(op, BinOp::Add | BinOp::Sub) {
            return false;
        }
        !of.is_signed() && other.is_signed()
    }

    pub fn no_binary(&self, op: BinOp, l: &Ty, r: &Ty) -> bool {
        use Kind::*;
        // An enum and a number: only `e + 1`, `e - 1`, and `== 0`.
        let case = |t: &Ty| matches!(t, Ty::Named(i, _) if self.decls[*i].is(newbf_parser::TypeKind::Enum) && self.is_typed_prim(*i)) && !self.may_have(t, op.as_str());
        let number = |t: &Ty| matches!(t, Ty::Prim(_));
        if (case(l) && number(r) || number(l) && case(r))
            && matches!(op, BinOp::Mul | BinOp::Div | BinOp::Mod | BinOp::Shl | BinOp::Shr | BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor)
        {
            return true;
        }
        let enums = |t: &Ty| matches!(t, Ty::Named(i, _) if self.decls[*i].is(newbf_parser::TypeKind::Enum) && self.files[self.decls[*i].file].user);
        if enums(l) && enums(r) && l != r && !self.may_have(l, op.as_str()) && !self.may_have(r, op.as_str()) && !self.may_have(l, "==") && !self.may_have(r, "==") {
            return true;
        }
        // N43: two `Result`s have no order (they stopped the program), nor have
        // what may be null and what has no order itself.
        if matches!(op, BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge) {
            let of = |t: &Ty| match t {
                Ty::Nullable(t) => Some((**t).clone()),
                _ => None,
            };
            if of(l).is_some() || of(r).is_some() {
                let (l, r) = (of(l).unwrap_or_else(|| l.clone()), of(r).unwrap_or_else(|| r.clone()));
                return matches!(l, Ty::Named(..)) && matches!(r, Ty::Named(..)) && self.no_binary(op, &l, &r);
            }
            if l == r && self.is_corlib(l, "Result") && matches!(l, Ty::Named(_, a) if matches!(a.first(), Some(Ty::Named(..)))) {
                return true;
            }
        }
        // N43: `n + "a"` of an `int? n` took the text's address.
        if let (Ty::Nullable(x), y) | (y, Ty::Nullable(x)) = (l, r)
            && matches!(**x, Ty::Prim(_))
            && matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod)
            && self.kind(y) == Some(Kind::Object)
        {
            return true;
        }
        let (Some(a), Some(b)) = (self.kind(l), self.kind(r)) else { return false };
        // (Our `StringView` is a `String` where one is wanted, and so is no
        // place to look for an operator; nor is `String` beside a number.)
        let (view, string) = (|t: &Ty| self.is_corlib(t, "StringView"), |t: &Ty| self.is_corlib(t, "String"));
        let sum = matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod);
        let odd = |t: &Ty| match t {
            Ty::Prim(p) => !p.is_char(),
            // (A constant text may be added to a constant `char8*`.)
            Ty::Ptr(t) => **t != Ty::Prim(Prim::C8),
            t => matches!(t, Ty::Array(..)),
        };
        if sum && (view(l) && view(r) || string(l) && odd(r) || odd(l) && string(r)) {
            return true;
        }
        // N43: `'a' + "b"` went on from the text's address.
        if sum && matches!(l, Ty::Prim(_)) && (string(r) || view(r)) {
            return true;
        }
        // (A character is moved by a number, and takes part in nothing else.)
        let chr = |t: &Ty| matches!(t, Ty::Prim(p) if p.is_char());
        if matches!(op, BinOp::Mul | BinOp::Div | BinOp::Mod) && chr(l) != chr(r) && number(l) && number(r) {
            return true;
        }
        // (What a type of the program declares takes what it says it takes.)
        let small = |t: &Ty| match t {
            Ty::Prim(p) if p.is_int() => vec![Ty::Prim(Prim::U8), Ty::Prim(Prim::I8)],
            _ => vec![],
        };
        let plain = |t: &Ty| matches!(t, Ty::Prim(_)) || self.only_symbols(t);
        if arithmetic(op)
            && (self.only_symbols(l) || self.only_symbols(r))
            && plain(l)
            && plain(r)
            && [l, r].iter().any(|t| self.may_have(t, op.as_str()))
        {
            let both = |l: &Ty, r: &Ty| self.symbol_gives(op.as_str(), &[l, r]).is_some();
            return !both(l, r) && !small(l).iter().any(|l| both(l, r)) && !small(r).iter().any(|r| both(l, r));
        }
        let syms: &[&str] = match op {
            BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge => &["<=>", "<", ">", "<=", ">="],
            BinOp::Ne => &["=="],
            _ => &[],
        };
        if [l, r].iter().any(|t| self.may_have(t, op.as_str()) || syms.iter().any(|s| self.may_have(t, s))) {
            return false;
        }
        let text = |t: &Ty| self.is_corlib(t, "String");
        let sums = matches!(op, BinOp::Add | BinOp::Sub);
        match op {
            BinOp::Add if text(l) && text(r) => false,
            BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod | BinOp::Shl | BinOp::Shr | BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor => {
                match (a, b) {
                    (Object | Struct, _) | (_, Object | Struct) => true,
                    (Bool, Bool) => !matches!(op, BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor),
                    (Bool, _) | (_, Bool) => true,
                    (Pointer, Pointer) => op != BinOp::Sub && !(op == BinOp::Add && matches!(l, Ty::Ptr(t) if **t == Ty::Prim(Prim::C8))),
                    (Pointer, Whole) => !sums,
                    (Whole, Pointer) => op != BinOp::Add,
                    (Pointer, _) | (_, Pointer) => true,
                    (Real, _) | (_, Real) => !matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod),
                    _ => false,
                }
            }
            BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge => match (a, b) {
                (Object | Struct, _) | (_, Object | Struct) => true,
                (Bool, _) | (_, Bool) => true,
                _ => false,
            },
            BinOp::Eq | BinOp::Ne => match (a, b) {
                // (An `Object` may hold one, and it is boxed to compare.)
                (Object, Whole | Real | Bool) | (Whole | Real | Bool, Object) => !self.is_corlib(l, "Object") && !self.is_corlib(r, "Object"),
                (Object, Struct) | (Struct, Object) => !(self.converts(&Val::of(l.clone()), r, None) != Tri::No || self.converts(&Val::of(r.clone()), l, None) != Tri::No),
                (Pointer, Real | Bool) | (Real | Bool, Pointer) => true,
                (Bool, Whole | Real) | (Whole | Real, Bool) => true,
                (Struct, Whole | Real | Bool | Pointer) | (Whole | Real | Bool | Pointer, Struct) => true,
                _ => false,
            },
            _ => false,
        }
    }

    /// The same of `-a`, `~a`, `a++`.
    pub fn no_unary(&self, sym: &str, t: &Ty) -> bool {
        use Kind::*;
        let Some(k) = self.kind(t) else { return false };
        if self.may_have(t, sym) || matches!(sym, "++" | "--") && self.may_have(t, &sym[..1]) {
            return false;
        }
        match k {
            Object | Struct | Bool => true,
            Pointer => !matches!(sym, "++" | "--"),
            Real => sym == "~",
            Whole => false,
        }
    }

    /// Whether `t`, or what it derives from, says something of the operator
    /// `sym` or converts itself to another type, or may.
    fn may_have(&self, t: &Ty, sym: &str) -> bool {
        let Ty::Named(id, _) = t else { return false };
        for i in self.bases_deep(*id).into_iter().chain([*id]) {
            if self.bases(i).iter().any(Option::is_none) && !self.files[self.decls[i].file].user {
                continue;
            }
            for p in &self.decls[i].parts {
                let src = self.src(p.file);
                // (An attribute may make it a vector.)
                if self.files[p.file].user && self.decls[i].is_value() && !p.td.attributes.is_empty() {
                    return true;
                }
                for m in &p.td.members {
                    let Member::Method { name, .. } = m else { continue };
                    let Some(s) = name.text(src).strip_prefix("operator").map(str::trim) else { continue };
                    // (A `Span` has no operators either.)
                    if s.starts_with("Span") && !self.files[p.file].user {
                        continue;
                    }
                    if s == sym || s.is_empty() || s.starts_with(|c: char| c.is_alphanumeric() || c == '_') {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// A struct or a class of the program whose operators are all plain ones:
    /// no conversion, and nothing that an attribute may change.
    fn only_symbols(&self, t: &Ty) -> bool {
        let Ty::Named(id, a) = t else { return false };
        a.is_empty()
            && self.files[self.decls[*id].file].user
            && !self.decls[*id].is(newbf_parser::TypeKind::Enum)
            && !self.is_typed_prim(*id)
            && !self.has_conversions(*id)
            && self.bases(*id).iter().all(Option::is_some)
            && self.decls[*id].parts.iter().all(|p| {
                p.td.attributes.is_empty()
                    && p.td.members.iter().all(|m| !matches!(m, Member::Method { name, attributes, .. } if name.text(self.src(p.file)).starts_with("operator") && !attributes.is_empty()))
            })
    }

    /// What operators have to do with `t`: nothing is said of one that is not
    /// known, or of an enum.
    fn kind(&self, t: &Ty) -> Option<Kind> {
        Some(match t {
            _ if t.is_open() => return None,
            Ty::Prim(Prim::Bool) => Kind::Bool,
            Ty::Prim(p) if p.is_float() => Kind::Real,
            Ty::Prim(_) => Kind::Whole,
            Ty::Ptr(_) => Kind::Pointer,
            Ty::Array(..) | Ty::Fn { dlg: true, .. } => Kind::Object,
            Ty::Tuple(_) | Ty::Sized(..) => Kind::Struct,
            Ty::Named(i, _) if self.decls[*i].td().is_none() || self.is_typed_prim(*i) => return None,
            Ty::Named(i, _) if self.decls[*i].is_value() => Kind::Struct,
            Ty::Named(i, _) if self.decls[*i].is(newbf_parser::TypeKind::Class) => Kind::Object,
            _ => return None,
        })
    }

    fn by_symbol(&self, op: BinOp, l: &Val, r: &Val) -> Option<Ty> {
        self.symbol_gives(op.as_str(), &[&l.ty, &r.ty])
    }

    /// N40: the operator `sym` that an enum of plain numbers (or a `struct Id :
    /// int`) among `of` declares: lowering has it as its number, so it is
    /// written as the method it is. Gives that method's name, with its enum's,
    /// and what it gives and takes.
    pub fn enum_operator(&self, sym: &str, of: &[&Ty]) -> Option<(Ty, String, Ty, Vec<Ty>)> {
        let mut loose = None;
        for t in of {
            let Ty::Named(i, _) = t else { continue };
            if !self.is_typed_prim(*i) {
                continue;
            }
            for p in &self.decls[*i].parts {
                let src = self.src(p.file);
                for m in &p.td.members {
                    let Member::Method { name, return_ty, params, generic_params, .. } = m else { continue };
                    if enum_operator_symbol(name.text(src)) != Some(sym) || params.len() != of.len() || !generic_params.is_empty() {
                        continue;
                    }
                    let here = self.place_in(*i, *p);
                    let tys: Vec<Ty> = params.iter().map(|p| self.ty(&p.ty, &here)).collect();
                    let found = || Some(((*t).clone(), if self.files[p.file].user { enum_operator_name(*name) } else { CORLIB_MINUS.into() }, self.ty(return_ty, &here), tys.clone()));
                    if tys.iter().zip(of).all(|(p, t)| p == *t) {
                        return found();
                    }
                    // (`d + .S`: the enum's own case.)
                    let fits = |(p, t): (&Ty, &&Ty)| match t {
                        Ty::Unknown => matches!(p, Ty::Named(..)),
                        t => self.converts(&Val::of((*t).clone()), p, None) == Tri::Yes,
                    };
                    if loose.is_none() && tys.iter().zip(of).all(fits) {
                        loose = found();
                    }
                }
            }
        }
        loose
    }

    /// N43: an enum of numbers that the program declares.
    pub fn own_enum(&self, t: &Ty) -> bool {
        matches!(t, Ty::Named(i, _) if self.decls[*i].is(newbf_parser::TypeKind::Enum) && self.files[self.decls[*i].file].user && !self.has_payload(*i))
    }

    /// The name of that enum's operator that makes one of `v`.
    pub fn enum_made_by(&self, v: &Val, to: &Ty, cast: bool) -> Option<String> {
        let Ty::Named(i, _) = to else { return None };
        let mut loose = None;
        for p in &self.decls[*i].parts {
            let src = self.src(p.file);
            for m in &p.td.members {
                let Member::Method { modifiers, name, return_ty, params, .. } = m else { continue };
                if !makes_enum(m, src) || !cast && (super::ty::has(modifiers, newbf_parser::Modifier::Explicit) || name.text(src).contains("explicit")) {
                    continue;
                }
                let here = self.place_in(*i, *p);
                let takes = self.ty(&params[0].ty, &here);
                if self.ty(return_ty, &here) != *to {
                    continue;
                }
                if takes == v.ty {
                    return Some(enum_operator_name(*name));
                }
                if loose.is_none() && self.converts(v, &takes, None) == Tri::Yes {
                    loose = Some(enum_operator_name(*name));
                }
            }
        }
        loose
    }

    /// The same of one operand, or of two.
    pub fn symbol_gives(&self, sym: &str, of: &[&Ty]) -> Option<Ty> {
        // Those of the operands' own types before any that they convert to.
        let mut got: [Option<Ty>; 2] = [None, None];
        for t in of {
            let mut at = (*t).clone();
            for _ in 0..20 {
                let Ty::Named(i, args) = &at else { break };
                let map: Vec<(&str, Ty)> = self.decls[*i].gps.iter().copied().zip(args.iter().cloned()).collect();
                for p in self.decls[*i].parts.iter().filter(|p| self.in_sight(**p)) {
                    let src = self.src(p.file);
                    for m in &p.td.members {
                        let Member::Method { name, return_ty, params, generic_params, .. } = m else { continue };
                        if name.text(src).strip_prefix("operator").map(str::trim) != Some(sym) || params.len() != of.len() {
                            continue;
                        }
                        let here = self.place_in(*i, *p);
                        let mut exact = generic_params.is_empty();
                        let mut fits = true;
                        for (p, t) in params.iter().zip(of).filter(|_| generic_params.is_empty()) {
                            let to = self.ty(&p.ty, &here).subst(&map);
                            exact &= to == **t;
                            fits &= self.converts(&Val::of((*t).clone()), &to, None) != Tri::No;
                        }
                        if !fits {
                            continue;
                        }
                        let ty = match self.resolve(return_ty, &here) {
                            Found::Ty(t) if generic_params.is_empty() => t.subst(&map),
                            _ => Ty::Unknown,
                        };
                        let got = &mut got[usize::from(!exact)];
                        match got {
                            None => *got = Some(ty),
                            Some(g) if *g == ty => {}
                            _ => *got = Some(Ty::Unknown),
                        }
                    }
                }
                match self.base_class(*i) {
                    Some(b) if b != at => at = b.subst(&map),
                    _ => break,
                }
            }
        }
        let [exact, loose] = got;
        exact.or(loose)
    }
}

/// `+` of `operator +`.
pub fn enum_operator_symbol(name: &str) -> Option<&str> {
    let s = name.strip_prefix("operator")?.trim();
    (!s.is_empty() && !s.starts_with(|c: char| c.is_alphanumeric())).then_some(s)
}

/// N41: the corlib's files are not edited: `TimeSpan`'s `-` has this name there
/// too, the one such operator it has.
const CORLIB_MINUS: &str = "__nboperator_minus";

/// N43: whether `m` is an operator that makes one type of another
/// (`operator Col(bool b)`, `Col operator implicit(bool b)`).
pub fn makes_enum(m: &Member, src: &str) -> bool {
    let Member::Method { name, params, generic_params, .. } = m else { return false };
    params.len() == 1
        && generic_params.is_empty()
        && name.text(src).strip_prefix("operator").is_some_and(|s| s.trim().starts_with(|c: char| c.is_alphabetic() || c == '_'))
}

/// What the operator of an enum whose name is at `name` is called.
pub fn enum_operator_name(name: newbf_lexer::Span) -> String {
    format!("__nboperator{}", name.lo)
}

impl Val {
    fn plain(self) -> Val {
        Val::of(self.ty)
    }
}
