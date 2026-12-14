//! N43: what a call in a constant gives, `int[Count(3)]`: a method of whole
//! numbers and truths is run here, as the length of an array is needed before
//! any code is made. What is more than that is `None`, and the caller says it.

use super::ty::{Index, Place, Prim, Ty, has};
use newbf_parser::{AssignOp, BinOp, Expr, Member, MethodBody, Modifier, Stmt, UnOp};

/// The steps one constant may take.
const STEPS: u32 = 200_000;
/// The calls within calls.
const DEEP: u32 = 120;

/// The names of a method being run, and their numbers.
type Names<'a> = Vec<(&'a str, Prim, i128)>;

enum Flow {
    On,
    Break,
    Continue,
    Return(i128),
}

impl<'a> Index<'a> {
    fn step(&self) -> Option<()> {
        let n = self.steps.get().checked_sub(1)?;
        self.steps.set(n);
        Some(())
    }

    /// `callee(args)`, written at `place`; `args` are worked out there.
    pub fn const_call(&self, callee: &'a Expr, args: &[i128], place: &Place<'a>, depth: u32) -> Option<i128> {
        if depth == 0 || self.calls.get() == 0 {
            self.steps.set(STEPS);
        }
        if self.calls.get() >= DEEP {
            return None;
        }
        let text = |s: newbf_lexer::Span| s.text(self.src(place.file));
        let mems = match callee {
            Expr::Ident(s) => self.members_at(text(*s), place)?.0,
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
                self.methods(&self.generic_here(&path, Vec::new(), place)?, text(*name))
            }
            _ => return None,
        };
        let mut fit = mems.iter().filter(|m| matches!(m.m, Member::Method { params, .. } if params.len() == args.len()));
        let (Some(m), None) = (fit.next(), fit.next()) else { return None };
        let Member::Method { modifiers, params, return_ty, generic_params, body, .. } = m.m else { return None };
        if !has(modifiers, Modifier::Static) || !generic_params.is_empty() || !self.files[m.part.file].user {
            return None;
        }
        let at = self.place_in(m.owner, m.part);
        let gives = self.number(return_ty, &at)?;
        let mut names: Names<'a> = Vec::new();
        for (p, v) in params.iter().zip(args) {
            let t = self.number(&p.ty, &at)?;
            names.push((p.name?.text(self.src(at.file)), t, fits(t, *v)?));
        }
        self.calls.set(self.calls.get() + 1);
        let v = match body {
            MethodBody::Expr(e) => self.value(e, &names, &at),
            MethodBody::Block(s) => match self.run(s, &mut names, &at) {
                Some(Flow::Return(v)) => Some(v),
                _ => None,
            },
            MethodBody::None => None,
        };
        self.calls.set(self.calls.get() - 1);
        fits(gives, v?)
    }

    fn number(&self, t: &'a newbf_parser::Type, at: &Place<'a>) -> Option<Prim> {
        match self.ty(t, at) {
            Ty::Prim(p) if p.is_int() || p == Prim::Bool => Some(p),
            _ => None,
        }
    }

    fn value(&self, e: &'a Expr, names: &Names<'a>, at: &Place<'a>) -> Option<i128> {
        self.step()?;
        let local = |n: &str| names.iter().rev().find(|x| x.0 == n).map(|x| Some(x.2));
        self.const_int(e, at, &local, 1).or_else(|| self.truth(e, at, &local, 1).map(i128::from))
    }

    /// Whether the constant condition `e` holds.
    pub fn truth(&self, e: &'a Expr, place: &Place<'a>, local: &dyn Fn(&str) -> Option<Option<i128>>, depth: u32) -> Option<bool> {
        let int = |e: &'a Expr| self.const_int(e, place, local, depth + 1);
        let of = |e: &'a Expr| self.truth(e, place, local, depth + 1);
        match e {
            Expr::Bool(s) => Some(s.text(self.src(place.file)) == "true"),
            Expr::Paren { inner, .. } => of(inner),
            Expr::Unary { op: UnOp::Not, operand, .. } => Some(!of(operand)?),
            Expr::Binary { op: BinOp::And, lhs, rhs, .. } => Some(of(lhs)? && of(rhs)?),
            Expr::Binary { op: BinOp::Or, lhs, rhs, .. } => Some(of(lhs)? || of(rhs)?),
            Expr::Binary { op, lhs, rhs, .. } => {
                let (a, b) = (int(lhs)?, int(rhs)?);
                match op {
                    BinOp::Lt => Some(a < b),
                    BinOp::Gt => Some(a > b),
                    BinOp::Le => Some(a <= b),
                    BinOp::Ge => Some(a >= b),
                    BinOp::Eq => Some(a == b),
                    BinOp::Ne => Some(a != b),
                    _ => None,
                }
            }
            Expr::Ident(_) | Expr::Member { .. } => int(e).map(|n| n != 0).or_else(|| {
                // `const bool cBig = cWide > 3;`
                let mems = match e {
                    Expr::Ident(s) => self.members_at(s.text(self.src(place.file)), place)?.0,
                    Expr::Member { base, name, .. } => {
                        let Expr::Ident(s) = &**base else { return None };
                        let t = self.generic_here(&[s.text(self.src(place.file))], Vec::new(), place)?;
                        self.members(&t, name.text(self.src(place.file))).0
                    }
                    _ => return None,
                };
                let m = mems.first()?;
                match m.m {
                    Member::Field { modifiers, init: Some(i), .. } if depth < 30 && has(modifiers, Modifier::Const) => {
                        self.truth(i, &self.place_in(m.owner, m.part), &|_| None, depth + 1)
                    }
                    _ => None,
                }
            }),
            Expr::Call { .. } => int(e).map(|n| n != 0),
            _ => None,
        }
    }

    fn set(&self, target: &'a Expr, names: &mut Names<'a>, at: &Place<'a>, to: impl Fn(i128) -> Option<i128>) -> Option<()> {
        let Expr::Ident(s) = target else { return None };
        let n = s.text(self.src(at.file));
        let x = names.iter_mut().rev().find(|x| x.0 == n)?;
        x.2 = fits(x.1, to(x.2)?)?;
        Some(())
    }

    /// An expression whose value nobody takes.
    fn act(&self, e: &'a Expr, names: &mut Names<'a>, at: &Place<'a>) -> Option<()> {
        self.step()?;
        match e {
            Expr::Assign { op, target, value, .. } => {
                let v = self.value(value, names, at)?;
                self.set(target, names, at, |x| match op {
                    AssignOp::Assign => Some(v),
                    AssignOp::Add => x.checked_add(v),
                    AssignOp::Sub => x.checked_sub(v),
                    AssignOp::Mul => x.checked_mul(v),
                    AssignOp::Div => x.checked_div(v),
                    AssignOp::Mod => x.checked_rem(v),
                    AssignOp::And => Some(x & v),
                    AssignOp::Or => Some(x | v),
                    AssignOp::Xor => Some(x ^ v),
                    AssignOp::Shl if (0..64).contains(&v) => x.checked_mul(1 << v),
                    AssignOp::Shr if (0..64).contains(&v) => Some(x >> v),
                    _ => None,
                })
            }
            Expr::PostInc { operand, .. } | Expr::Unary { op: UnOp::PreInc, operand, .. } => self.set(operand, names, at, |x| Some(x + 1)),
            Expr::PostDec { operand, .. } | Expr::Unary { op: UnOp::PreDec, operand, .. } => self.set(operand, names, at, |x| Some(x - 1)),
            _ => None,
        }
    }

    fn run(&self, s: &'a Stmt, names: &mut Names<'a>, at: &Place<'a>) -> Option<Flow> {
        self.step()?;
        let n = names.len();
        let flow = match s {
            Stmt::Block { stmts, .. } => {
                let mut flow = Flow::On;
                for s in stmts {
                    flow = self.run(s, names, at)?;
                    if !matches!(flow, Flow::On) {
                        break;
                    }
                }
                flow
            }
            Stmt::Empty(_) => Flow::On,
            Stmt::Expr { expr, .. } => {
                self.act(expr, names, at)?;
                Flow::On
            }
            // (`var v;` is a parameter's own copy.)
            Stmt::Local { ty: None, name, init: None, .. } if names.iter().any(|x| x.0 == name.text(self.src(at.file))) => Flow::On,
            // (These stay for what follows.)
            Stmt::Local { ty, name, init: Some(init), .. } => {
                let v = self.value(init, names, at)?;
                let t = match ty {
                    Some(t) if !matches!(t, newbf_parser::Type::Var(_)) => self.number(t, at)?,
                    _ => Prim::Int,
                };
                names.push((name.text(self.src(at.file)), t, fits(t, v)?));
                return Some(Flow::On);
            }
            Stmt::Locals { decls, .. } => {
                for d in decls {
                    self.run(d, names, at)?;
                }
                return Some(Flow::On);
            }
            Stmt::If { cond, then, els, .. } => match (self.value(cond, names, at)? != 0, els) {
                (true, _) => self.run(then, names, at)?,
                (false, Some(e)) => self.run(e, names, at)?,
                (false, None) => Flow::On,
            },
            Stmt::While { cond, body, .. } => self.round(Some(cond), &[], body, names, at)?,
            Stmt::For { init, init_extra, cond, update, update_extra, body, .. } => {
                for s in init.iter().map(|s| &**s).chain(init_extra) {
                    self.run(s, names, at)?;
                }
                let after: Vec<&'a Expr> = update.iter().chain(update_extra).collect();
                self.round(cond.as_ref(), &after, body, names, at)?
            }
            // `for (int i < n)`, `for (let i in 0..<n)`
            Stmt::ForEach { name, iter, body, .. } => {
                let word = self.src(at.file).get(name.hi as usize..iter.span().lo as usize)?.trim();
                let (from, to) = match iter {
                    _ if word == "<" => (0, self.value(iter, names, at)?),
                    _ if word == "<=" => (0, self.value(iter, names, at)? + 1),
                    Expr::Binary { op: BinOp::Range, lhs, rhs, .. } => (self.value(lhs, names, at)?, self.value(rhs, names, at)?),
                    Expr::Binary { op: BinOp::ClosedRange, lhs, rhs, .. } => (self.value(lhs, names, at)?, self.value(rhs, names, at)? + 1),
                    _ => return None,
                };
                let mut flow = Flow::On;
                names.push((name.text(self.src(at.file)), Prim::Int, from));
                while names[n].2 < to {
                    self.step()?;
                    flow = self.run(body, names, at)?;
                    if matches!(flow, Flow::Break | Flow::Return(_)) {
                        break;
                    }
                    names[n].2 += 1;
                }
                if matches!(flow, Flow::Return(_)) { flow } else { Flow::On }
            }
            Stmt::Return { value: Some(v), .. } => Flow::Return(self.value(v, names, at)?),
            Stmt::Break { label: None, .. } => Flow::Break,
            Stmt::Continue { label: None, .. } => Flow::Continue,
            _ => return None,
        };
        names.truncate(n);
        Some(flow)
    }

    fn round(&self, cond: Option<&'a Expr>, after: &[&'a Expr], body: &'a Stmt, names: &mut Names<'a>, at: &Place<'a>) -> Option<Flow> {
        loop {
            if let Some(c) = cond
                && self.value(c, names, at)? == 0
            {
                return Some(Flow::On);
            }
            match self.run(body, names, at)? {
                Flow::Break => return Some(Flow::On),
                r @ Flow::Return(_) => return Some(r),
                _ => {}
            }
            for e in after {
                self.act(e, names, at)?;
            }
        }
    }
}

fn fits(t: Prim, v: i128) -> Option<i128> {
    match t {
        Prim::Bool => Some(i128::from(v != 0)),
        t => t.holds(v).then_some(v),
    }
}
