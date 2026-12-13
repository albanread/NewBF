//! N41: `[ThreadStatic]` fields. Each thread has a variable of its own, which
//! starts as the field's constant value (an initializer that must run is run
//! by the main thread alone, as upstream's).
//!
//! Lowering knows nothing of it: the field is a global like any other. When
//! the module is complete, every address taken of that global becomes a call
//! of the runtime, which gives the calling thread's copy. No thread-local
//! storage of the object format is used: the JIT has none to offer inside a
//! static program.

use std::cell::RefCell;
use std::collections::HashSet;

use newbf_ir::{Callee, Function, InstData, InstId, InstKind, IrType, Module, Value};

/// What a program that starts threads calls at its end.
pub(crate) const WAIT: &str = "newbf_threads_wait";
const GET: &str = "newbf_thread_static";

thread_local! {
    static NOTED: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
}

pub(crate) fn clear() {
    NOTED.with(|n| n.borrow_mut().clear());
}

/// The global `sym` is a thread's own.
pub(crate) fn note(sym: &str) {
    NOTED.with(|n| n.borrow_mut().insert(sym.to_string()));
}

pub(crate) fn rewrite(m: &mut Module) {
    let noted = NOTED.with(|n| std::mem::take(&mut *n.borrow_mut()));
    if noted.is_empty() {
        return;
    }
    let types: std::collections::HashMap<String, IrType> =
        m.globals.iter().filter(|g| noted.contains(&g.name)).map(|g| (g.name.clone(), g.ty)).collect();
    let mut used = false;
    for f in m.funcs.iter_mut().filter(|f| !f.is_extern) {
        used |= in_function(f, &types);
    }
    if used && !m.funcs.iter().any(|f| f.name == GET) {
        let param = |name: &str, ty| newbf_ir::Param { name: Some(name.into()), ty };
        m.declare_extern(GET, vec![param("p", IrType::Ptr), param("size", IrType::I64)], IrType::Ptr);
    }
}

fn in_function(f: &mut Function, types: &std::collections::HashMap<String, IrType>) -> bool {
    let mut used = false;
    for b in 0..f.blocks.len() {
        let mut i = 0;
        while i < f.blocks[b].insts.len() {
            let id = f.blocks[b].insts[i];
            let at = id.0 as usize;
            i += 1;
            let InstKind::GlobalAddr { name } = &f.insts[at].kind else { continue };
            let Some(&ty) = types.get(name) else { continue };
            used = true;
            let span = f.insts[at].span;
            let global = InstData { kind: f.insts[at].kind.clone(), ty: IrType::Ptr, span };
            let mut before = Vec::new();
            let mut push = |f: &mut Function, d: InstData| {
                let id = InstId(f.insts.len() as u32);
                f.insts.push(d);
                before.push(id);
                id
            };
            let addr = push(f, global);
            let size = match ty {
                IrType::Struct(struct_id) => {
                    Value::Inst(push(f, InstData { kind: InstKind::SizeOf { struct_id }, ty: IrType::I64, span }))
                }
                IrType::Int { bits, .. } | IrType::Float { bits } => Value::int((bits as i128 / 8).max(1), IrType::I64),
                IrType::Bool => Value::int(1, IrType::I64),
                _ => Value::int(8, IrType::I64),
            };
            f.insts[at].kind =
                InstKind::Call { callee: Callee { name: GET.into() }, args: vec![Value::Inst(addr), size] };
            let n = before.len();
            f.blocks[b].insts.splice(i - 1..i - 1, before);
            i += n;
        }
    }
    used
}
