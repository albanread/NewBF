//! N10: the `undef` lint.
//!
//! An `undef` that reaches a value is a miscompile that one target can hide:
//! on 11 Dec a `.Err(.InvalidChar)` payload lowered to `undef` read right on
//! arm64 and wrong on x86-64. This pass finds every `undef` operand on a
//! reachable path of a lowered [`Function`], so the compiler can refuse it
//! with a diagnostic instead of building a program whose value is luck.
//!
//! Flagged, in blocks reachable from `entry`:
//! - any `undef` operand of an instruction (a stored value, a call argument,
//!   an arithmetic/compare/cast/select operand, an address);
//! - a `ret undef`, a branch on `undef`;
//! - a phi incoming `undef` from a reachable predecessor.
//!
//! Not flagged: anything in an unreachable block, and a `Void`-typed `undef`
//! used where no value is consumed (a discarded expression result).

use newbf_lexer::Span;

use crate::func::Function;
use crate::inst::{Const, InstKind, Terminator, Value};
use crate::ty::IrType;

/// One `undef` that reaches a value.
#[derive(Clone, Debug, PartialEq)]
pub struct UndefUse {
    /// The function it is in (mangled name).
    pub func: String,
    /// What consumes it (`store`, `call Foo arg 1`, `ret`, …).
    pub what: String,
    /// The span of the statement that produced it, when known.
    pub span: Option<Span>,
}

fn is_undef(v: &Value) -> Option<IrType> {
    match v {
        Value::Const(Const::Undef(t)) => Some(*t),
        _ => None,
    }
}

/// Blocks reachable from `entry`, by index.
pub fn reachable_blocks(f: &Function) -> Vec<bool> {
    let mut seen = vec![false; f.blocks.len()];
    if f.blocks.is_empty() {
        return seen;
    }
    let mut stack = vec![0usize];
    while let Some(b) = stack.pop() {
        if std::mem::replace(&mut seen[b], true) {
            continue;
        }
        match &f.blocks[b].term {
            Terminator::Br(t) => stack.push(t.0 as usize),
            Terminator::CondBr { then, els, .. } => {
                stack.push(then.0 as usize);
                stack.push(els.0 as usize);
            }
            Terminator::Ret(_) | Terminator::Unreachable => {}
        }
    }
    seen
}

/// Whether an operand of `k` is `undef`.
fn has_undef(k: &InstKind) -> bool {
    let u = |v: &Value| is_undef(v).is_some();
    match k {
        InstKind::Bin { lhs, rhs, .. } | InstKind::Cmp { lhs, rhs, .. } => u(lhs) || u(rhs),
        InstKind::Cast { val, .. } => u(val),
        InstKind::Load { ptr } => u(ptr),
        InstKind::Store { ptr, val } => u(ptr) || u(val),
        InstKind::FieldAddr { base, .. } => u(base),
        InstKind::ElemAddr { base, index, .. } => u(base) || u(index),
        InstKind::Call { args, .. } => args.iter().any(u),
        InstKind::CallIndirect { callee, args } => u(callee) || args.iter().any(u),
        InstKind::Phi { incomings } => incomings.iter().any(|(_, v)| u(v)),
        InstKind::Select { cond, a, b } => u(cond) || u(a) || u(b),
        InstKind::LoadTypeId { obj } | InstKind::LoadDestroy { obj } => u(obj),
        InstKind::VtableBase { hdr } => u(hdr),
        InstKind::Alloca { .. } | InstKind::SizeOf { .. } | InstKind::GlobalAddr { .. } | InstKind::Trap { .. } => false,
    }
}

/// Every `undef` that reaches a value in `f` (empty for an extern).
pub fn undef_uses(f: &Function) -> Vec<UndefUse> {
    let mut out = Vec::new();
    if f.is_extern {
        return out;
    }
    let reach = reachable_blocks(f);
    let mut hit = |what: String, span: Option<Span>| {
        out.push(UndefUse {
            func: f.name.clone(),
            what,
            span,
        })
    };
    for (bi, b) in f.blocks.iter().enumerate() {
        if !reach[bi] {
            continue;
        }
        for id in &b.insts {
            let d = f.inst(*id);
            // N37: most have none; the texts below are made for those that do.
            if !has_undef(&d.kind) {
                continue;
            }
            let ops: Vec<(String, &Value)> = match &d.kind {
                InstKind::Bin { op, lhs, rhs } => vec![
                    (op.mnemonic().to_string(), lhs),
                    (op.mnemonic().to_string(), rhs),
                ],
                InstKind::Cmp { pred, lhs, rhs } => vec![
                    (format!("cmp {}", pred.mnemonic()), lhs),
                    (format!("cmp {}", pred.mnemonic()), rhs),
                ],
                InstKind::Cast { kind, val } => vec![(kind.mnemonic().to_string(), val)],
                InstKind::Load { ptr } => vec![("load address".into(), ptr)],
                InstKind::Store { ptr, val } => {
                    vec![("store address".into(), ptr), ("stored value".into(), val)]
                }
                InstKind::FieldAddr { base, .. } => vec![("field address".into(), base)],
                InstKind::ElemAddr { base, index, .. } => vec![
                    ("element address".into(), base),
                    ("element index".into(), index),
                ],
                InstKind::Call { callee, args } => args
                    .iter()
                    .enumerate()
                    .map(|(i, a)| (format!("argument {i} of `{}`", callee.name), a))
                    .collect(),
                InstKind::CallIndirect { callee, args } => {
                    let mut v = vec![("indirect callee".to_string(), callee)];
                    v.extend(
                        args.iter()
                            .enumerate()
                            .map(|(i, a)| (format!("argument {i} of an indirect call"), a)),
                    );
                    v
                }
                InstKind::Phi { incomings } => incomings
                    .iter()
                    .filter(|(p, _)| reach.get(p.0 as usize).copied().unwrap_or(false))
                    .map(|(_, v)| ("phi incoming".to_string(), v))
                    .collect(),
                InstKind::Select { cond, a, b } => vec![
                    ("select condition".into(), cond),
                    ("select operand".into(), a),
                    ("select operand".into(), b),
                ],
                InstKind::LoadTypeId { obj } | InstKind::LoadDestroy { obj } => {
                    vec![("object header".into(), obj)]
                }
                InstKind::VtableBase { hdr } => vec![("vtable header".into(), hdr)],
                InstKind::Alloca { .. }
                | InstKind::SizeOf { .. }
                | InstKind::GlobalAddr { .. }
                | InstKind::Trap { .. } => vec![],
            };
            for (what, v) in ops {
                if let Some(t) = is_undef(v) {
                    // A phi merging a discarded void result carries no value.
                    if t == IrType::Void && matches!(d.kind, InstKind::Phi { .. }) {
                        continue;
                    }
                    hit(format!("{what} is undef:{}", t.mnemonic()), d.span);
                }
            }
        }
        match &b.term {
            Terminator::Ret(Some(v)) if f.ret != IrType::Void => {
                if let Some(t) = is_undef(v) {
                    hit(format!("returned value is undef:{}", t.mnemonic()), b.term_span);
                }
            }
            Terminator::CondBr { cond, .. } => {
                if is_undef(cond).is_some() {
                    hit("branch condition is undef".into(), b.term_span);
                }
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::func::{FunctionBuilder, Param};

    #[test]
    fn flags_reachable_undef_and_skips_unreachable() {
        let mut fb = FunctionBuilder::new("f", vec![Param { name: None, ty: IrType::Ptr }], IrType::I32);
        let dead = fb.create_block("dead");
        fb.store(fb.param(0), Value::Const(Const::Undef(IrType::I32)));
        fb.ret(Some(Value::Const(Const::Undef(IrType::I32))));
        fb.switch_to(dead);
        fb.ret(Some(Value::Const(Const::Undef(IrType::I32))));
        let f = fb.finish();
        let hits = undef_uses(&f);
        assert_eq!(hits.len(), 2, "{hits:?}");
        assert!(hits[0].what.contains("stored value"));
        assert!(hits[1].what.contains("returned value"));
    }

    #[test]
    fn zero_is_not_undef() {
        let mut fb = FunctionBuilder::new("g", vec![Param { name: None, ty: IrType::Ptr }], IrType::Void);
        fb.store(fb.param(0), Value::Const(Const::Zero(IrType::I32)));
        fb.ret(None);
        assert!(undef_uses(&fb.finish()).is_empty());
    }
}
