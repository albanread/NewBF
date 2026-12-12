//! Parameters passed by address: every `in` parameter, and a large struct, as
//! upstream passes them.
//!
//! Lowering makes a body that takes the address of such a parameter ([`note`]
//! keeps which ones are `in`; a large struct is known by its type), and calls
//! that pass values. When the module is complete, [`rewrite`] gives each call
//! the place the argument was read from, or a place on the stack for a value
//! that has none. That holds for calls by name and for those through a vtable,
//! an interface, a `function` or a delegate, so there is one form of each
//! method.

use crate::fxmap::HashMap;
use std::cell::RefCell;

use newbf_ir::{Const, Function, InstData, InstId, InstKind, IrType, Module, Value};

thread_local! {
    /// The `in` parameters of each method, as indices of IR parameters.
    static NOTED: RefCell<HashMap<String, Vec<usize>>> = RefCell::new(HashMap::default());
    /// The calls through a pointer of each function that pass `in` arguments.
    /// Functions made from values whose `in` parameters are still to become
    /// addresses.
    static THUNKS: RefCell<HashMap<String, Vec<usize>>> = RefCell::new(HashMap::default());
    static CALLS: RefCell<HashMap<String, Vec<(u32, Vec<usize>)>>> = RefCell::new(HashMap::default());
    /// The calls of a function value, whose target comes first as yet.
    static FN_CALLS: RefCell<HashMap<String, Vec<u32>>> = RefCell::new(HashMap::default());
}

pub(crate) fn clear() {
    NOTED.with(|n| n.borrow_mut().clear());
    CALLS.with(|n| n.borrow_mut().clear());
    THUNKS.with(|n| n.borrow_mut().clear());
    FN_CALLS.with(|n| n.borrow_mut().clear());
}

/// The method `name` takes its parameters at `which` by address.
pub(crate) fn note(name: &str, which: Vec<usize>) {
    if !which.is_empty() {
        NOTED.with(|n| n.borrow_mut().insert(name.to_string(), which));
    }
}

/// The call `call` (through a pointer) in `func` passes the arguments at
/// `which` by address.
pub(crate) fn note_call(func: &str, call: &Value, which: Vec<usize>) {
    if let (Value::Inst(id), false) = (call, which.is_empty()) {
        CALLS.with(|n| n.borrow_mut().entry(func.to_string()).or_default().push((id.0, which)));
    }
}

/// Every call through a pointer in `f` passes the arguments at `which` so.
pub(crate) fn note_calls(f: &Function, which: Vec<usize>) {
    for (i, d) in f.insts.iter().enumerate() {
        if matches!(d.kind, InstKind::CallIndirect { .. }) {
            note_call(&f.name, &Value::Inst(InstId(i as u32)), which.clone());
        }
    }
}

/// `name`, a function made from values, has `in` parameters at `which`.
pub(crate) fn note_thunk(name: &str, which: Vec<usize>) {
    if !which.is_empty() {
        note(name, which.clone());
        THUNKS.with(|n| n.borrow_mut().insert(name.to_string(), which));
    }
}

/// The call `call` (through a pointer) in `func` is of a function value: its
/// target comes first in the arguments.
pub(crate) fn note_fn_value_call(func: &str, call: &Value) {
    if let Value::Inst(id) = call {
        FN_CALLS.with(|n| n.borrow_mut().entry(func.to_string()).or_default().push(id.0));
    }
}

/// N40: a function value's target goes last. Lowering writes it first, as
/// `$self` or `$env` before the parameters; here it moves behind them. So the
/// code of a method or of a lambda that captures nothing is a C function
/// pointer (C passes one argument less, and the code never reads it), and a C
/// function pointer is the code of a function value (it gets one argument more
/// than it reads).
pub(crate) fn target_last(m: &mut Module) {
    let calls = FN_CALLS.with(|n| std::mem::take(&mut *n.borrow_mut()));
    let mut moved: crate::fxmap::HashMap<String, u32> = Default::default();
    for f in &mut m.funcs {
        let n = f.params.len() as u32;
        if f.is_extern || n < 2 || !matches!(f.params[0].name.as_deref(), Some("$self" | "$env")) {
            continue;
        }
        moved.insert(f.name.clone(), n);
        f.params.rotate_left(1);
        let shift = |v: &mut Value| {
            if let Value::Param(i) = v {
                *i = if *i == 0 { n - 1 } else { *i - 1 };
            }
        };
        f.insts.iter_mut().for_each(|d| d.kind.for_each_value_mut(shift));
        f.blocks.iter_mut().for_each(|b| b.term.for_each_value_mut(shift));
    }
    for f in &mut m.funcs {
        for d in &mut f.insts {
            if let InstKind::Call { callee, args } = &mut d.kind
                && args.len() > 1
                && moved.contains_key(&callee.name)
            {
                args.rotate_left(1);
            }
        }
        for &at in calls.get(&f.name).into_iter().flatten() {
            if let Some(InstKind::CallIndirect { args, .. }) = f.insts.get_mut(at as usize).map(|d| &mut d.kind) {
                args.rotate_left(1);
            }
        }
    }
}

/// `large[id]`: the struct `id` goes by address.
pub(crate) fn rewrite(m: &mut Module, large: &[bool]) {
    let noted = NOTED.with(|n| std::mem::take(&mut *n.borrow_mut()));
    let calls = CALLS.with(|n| std::mem::take(&mut *n.borrow_mut()));
    let thunks = THUNKS.with(|n| std::mem::take(&mut *n.borrow_mut()));
    let is_large = |t: IrType| matches!(t, IrType::Struct(id) if large.get(id.0 as usize) == Some(&true));
    let externs: crate::fxmap::HashSet<String> =
        m.funcs.iter().filter(|f| f.is_extern && f.params.iter().any(|p| is_large(p.ty))).map(|f| f.name.clone()).collect();
    for f in &mut m.funcs {
        if f.is_extern {
            continue;
        }
        // A body made from values (a thunk): read them from their address.
        let which = if thunks.is_empty() { None } else { thunks.get(&f.name) };
        for i in 0..f.params.len() {
            if is_large(f.params[i].ty) || which.is_some_and(|w| w.contains(&i)) {
                load_param(f, i as u32);
            }
        }
        let own = if calls.is_empty() { None } else { calls.get(&f.name) };
        for at in 0..f.insts.len() {
            let (args, which) = match &f.insts[at].kind {
                InstKind::Call { args, .. } if args.is_empty() => continue,
                InstKind::Call { callee, args } => {
                    let ins = if noted.is_empty() { None } else { noted.get(&callee.name) };
                    let which: Vec<usize> = (0..args.len())
                        .filter(|i| ins.is_some_and(|w| w.contains(i)) || value_ty(f, &args[*i]).is_some_and(is_large))
                        .collect();
                    if which.is_empty() || externs.contains(&callee.name) {
                        continue;
                    }
                    (args.clone(), which)
                }
                InstKind::CallIndirect { args, .. } => {
                    let ins = own.and_then(|c| c.iter().find(|c| c.0 as usize == at)).map(|c| &c.1);
                    let which: Vec<usize> = (0..args.len())
                        .filter(|i| ins.is_some_and(|w| w.contains(i)) || value_ty(f, &args[*i]).is_some_and(is_large))
                        .collect();
                    if which.is_empty() {
                        continue;
                    }
                    (args.clone(), which)
                }
                _ => continue,
            };
            let args = pass_places(f, at, args, &which);
            match &mut f.insts[at].kind {
                InstKind::Call { args: a, .. } | InstKind::CallIndirect { args: a, .. } => *a = args,
                _ => unreachable!(),
            }
        }
    }
}

fn value_ty(f: &Function, v: &Value) -> Option<IrType> {
    match v {
        Value::Inst(id) => Some(f.insts[id.0 as usize].ty),
        Value::Param(i) => f.params.get(*i as usize).map(|p| p.ty),
        Value::Const(Const::Zero(t) | Const::Undef(t) | Const::Int(_, t) | Const::Float(_, t)) => Some(*t),
        Value::Const(Const::Bool(_)) => Some(IrType::Bool),
        Value::Const(_) => Some(IrType::Ptr),
    }
}

/// The parameter `i` of `f` becomes an address; what used it uses a load.
fn load_param(f: &mut Function, i: u32) {
    let ty = f.params[i as usize].ty;
    let was = Value::Param(i);
    let load = InstId(f.insts.len() as u32);
    for d in &mut f.insts {
        d.kind.for_each_value_mut(|v| {
            if *v == was {
                *v = Value::Inst(load);
            }
        });
    }
    for b in &mut f.blocks {
        b.term.for_each_value_mut(|v| {
            if *v == was {
                *v = Value::Inst(load);
            }
        });
    }
    f.insts.push(InstData { kind: InstKind::Load { ptr: was }, ty, span: None });
    f.blocks[0].insts.insert(0, load);
    f.params[i as usize].ty = IrType::Ptr;
}

fn pass_places(f: &mut Function, at: usize, mut args: Vec<Value>, which: &[usize]) -> Vec<Value> {
    let mut stores = Vec::new();
    for &i in which {
        let Some(ty) = value_ty(f, &args[i]) else { continue };
        let place = match &args[i] {
            Value::Inst(id) => match &f.insts[id.0 as usize].kind {
                InstKind::Load { ptr } => Some(ptr.clone()),
                _ => None,
            },
            _ => None,
        };
        args[i] = place.unwrap_or_else(|| {
            let slot = InstId(f.insts.len() as u32);
            f.insts.push(InstData { kind: InstKind::Alloca { elem: ty }, ty: IrType::Ptr, span: None });
            f.blocks[0].insts.insert(0, slot);
            // A value nobody gave (`S s = ?;` read whole) leaves the slot as it is.
            if !matches!(args[i], Value::Const(Const::Undef(_))) {
                let st = InstId(f.insts.len() as u32);
                let kind = InstKind::Store { ptr: Value::Inst(slot), val: args[i].clone() };
                f.insts.push(InstData { kind, ty: IrType::Void, span: f.insts[at].span });
                stores.push(st);
            }
            Value::Inst(slot)
        });
    }
    if !stores.is_empty() {
        for b in &mut f.blocks {
            if let Some(p) = b.insts.iter().position(|i| i.0 as usize == at) {
                b.insts.splice(p..p, stores);
                break;
            }
        }
    }
    args
}
