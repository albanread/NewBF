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

impl<'a> Index<'a> {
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
        if is_const(r) {
            match self.converts(r, &l.ty, within) {
                Tri::Yes => return l.ty.clone(),
                Tri::Maybe => return Ty::Unknown,
                Tri::No => {}
            }
        }
        if l.untyped {
            match self.converts(l, &r.ty, within) {
                Tri::Yes => return r.ty.clone(),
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

    /// The same of one operand, or of two.
    pub fn symbol_gives(&self, sym: &str, of: &[&Ty]) -> Option<Ty> {
        // Those of the operands' own types before any that they convert to.
        let mut got: [Option<Ty>; 2] = [None, None];
        for t in of {
            let mut at = (*t).clone();
            for _ in 0..20 {
                let Ty::Named(i, args) = &at else { break };
                let map: Vec<(&str, Ty)> = self.decls[*i].gps.iter().copied().zip(args.iter().cloned()).collect();
                for p in &self.decls[*i].parts {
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

/// What the operator of an enum whose name is at `name` is called.
pub fn enum_operator_name(name: newbf_lexer::Span) -> String {
    format!("__nboperator{}", name.lo)
}

impl Val {
    fn plain(self) -> Val {
        Val::of(self.ty)
    }
}
