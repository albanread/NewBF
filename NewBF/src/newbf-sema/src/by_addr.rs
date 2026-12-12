//! N36: parameters passed by address: every `in` parameter, and a large
//! struct whose address the method takes, as upstream passes them.
//!
//! Lowering gives such a method `F` a body named `F$ref` that takes the
//! addresses ([`note`]). When the module is complete, [`rewrite`] turns each
//! direct call of `F` into one of `F$ref` with the place the argument was
//! read from (a value that has none gets one on the stack), and makes `F`
//! itself, which takes the values, for the callers that have only its
//! address: a vtable, an interface, a `function`, a delegate.

use std::cell::RefCell;
use crate::fxmap::HashMap;

use newbf_ir::{Function, FunctionBuilder, InstData, InstId, InstKind, IrType, Module, Param, Value};

struct ByAddr {
    params: Vec<Param>,
    ret: IrType,
    which: Vec<usize>,
}

thread_local! {
    static NOTED: RefCell<HashMap<String, ByAddr>> = RefCell::new(HashMap::default());
}

pub(crate) fn clear() {
    NOTED.with(|n| n.borrow_mut().clear());
}

/// The method `name` with `params` takes those at `which` by address: the
/// name and the parameters of its body.
pub(crate) fn note(name: String, params: Vec<Param>, ret: IrType, which: Vec<usize>) -> (String, Vec<Param>) {
    let mut by = params.clone();
    for &i in &which {
        by[i].ty = IrType::Ptr;
    }
    let body = format!("{name}$ref");
    NOTED.with(|n| n.borrow_mut().insert(name, ByAddr { params, ret, which }));
    (body, by)
}

pub(crate) fn rewrite(m: &mut Module) {
    let noted = NOTED.with(|n| std::mem::take(&mut *n.borrow_mut()));
    if noted.is_empty() {
        return;
    }
    let mut names: Vec<&String> = noted.keys().filter(|n| m.funcs.iter().any(|f| f.name == format!("{n}$ref"))).collect();
    names.sort();
    for name in &names {
        let b = &noted[*name];
        let mut fb = FunctionBuilder::new((*name).clone(), b.params.clone(), b.ret);
        let args = (0..b.params.len()).map(|i| Value::Param(i as u32)).collect();
        let r = fb.call((*name).clone(), args, b.ret);
        fb.ret((b.ret != IrType::Void).then_some(r));
        m.add_function(fb.finish());
    }
    for f in &mut m.funcs {
        calls_by_addr(f, &noted, &names);
    }
}

fn calls_by_addr(f: &mut Function, noted: &HashMap<String, ByAddr>, names: &[&String]) {
    for at in 0..f.insts.len() {
        let InstKind::Call { callee, args } = &f.insts[at].kind else { continue };
        let Some(b) = noted.get(&callee.name) else { continue };
        if args.len() != b.params.len() || !names.contains(&&callee.name) {
            continue;
        }
        let (mut callee, mut args) = (callee.clone(), args.clone());
        let mut stores = Vec::new();
        for &i in &b.which {
            let ty = b.params[i].ty;
            let place = match &args[i] {
                Value::Inst(id) => match &f.insts[id.0 as usize] {
                    InstData { kind: InstKind::Load { ptr }, ty: t, .. } if *t == ty => Some(ptr.clone()),
                    _ => None,
                },
                _ => None,
            };
            args[i] = place.unwrap_or_else(|| {
                let slot = InstId(f.insts.len() as u32);
                f.insts.push(InstData { kind: InstKind::Alloca { elem: ty }, ty: IrType::Ptr, span: None });
                f.blocks[0].insts.insert(0, slot);
                let st = InstId(f.insts.len() as u32);
                let kind = InstKind::Store { ptr: Value::Inst(slot), val: args[i].clone() };
                f.insts.push(InstData { kind, ty: IrType::Void, span: f.insts[at].span });
                stores.push(st);
                Value::Inst(slot)
            });
        }
        callee.name.push_str("$ref");
        f.insts[at].kind = InstKind::Call { callee, args };
        if !stores.is_empty() {
            for b in &mut f.blocks {
                if let Some(p) = b.insts.iter().position(|i| i.0 as usize == at) {
                    b.insts.splice(p..p, stores);
                    break;
                }
            }
        }
    }
}
