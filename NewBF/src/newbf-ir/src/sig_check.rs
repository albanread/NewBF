//! N19: a call through a function pointer must agree with its callee, checked
//! on NewBF's own IR.
//!
//! N18 checked this in the backend: it cloned the LLVM module, ran SROA,
//! inlining and GVN on the clone, and compared each indirect call that folded
//! to a known function. That cost about 25% of every compile. This pass
//! answers the same question on the IR NewBF emits, in one linear sweep per
//! round, with no LLVM work:
//!
//! - a function value is a `globaladdr @f` of a function `f`;
//! - it flows through stores and loads of the same address (an `alloca` or a
//!   field of one, found by walking `fieldaddr` chains), whole-struct copies
//!   (a `$Func {code, target}` loaded and stored elsewhere), `select`, `phi`,
//!   pointer casts, direct-call arguments (by value or by pointer to the
//!   pointee) and return values;
//! - a `callind` whose callee can hold `f` is checked against `f`'s
//!   signature: same arity, same result, same argument types (as LLVM sees
//!   them: `&sN` and `ptr` are both `ptr`, signedness does not count).
//!
//! The analysis is flow-insensitive: a location holds every function stored
//! to it anywhere in its function. NewBF gives each local and each field its
//! own address, and a Beef local of function type holds one signature, so
//! this does not merge unrelated values. A callee known only at run time (a
//! vtable slot, a delegate read from a heap object filled elsewhere) is not
//! resolved, as in N18.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::func::Function;
use crate::inst::{CastKind, Const, InstKind, Value};
use crate::module::Module;
use crate::ty::IrType;

/// A set of function indices (into `Module::funcs`).
type FnSet = BTreeSet<u32>;
/// What a value may carry: for each field path inside it (`[]` = the value
/// itself), the functions that may be stored there.
type Content = BTreeMap<Vec<u32>, FnSet>;

/// The root of an address: a local slot, the pointee of a pointer parameter,
/// or the pointee of some other pointer value (keyed by its instruction).
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
enum Root {
    Inst(u32),
    Param(u32),
}

#[derive(Default)]
struct Summary {
    /// Per parameter: what the argument value may carry.
    param_val: HashMap<u32, Content>,
    /// Per pointer parameter: what its pointee may carry.
    param_mem: HashMap<u32, Content>,
    /// What the return value may carry.
    ret: Content,
}

fn merge(into: &mut Content, from: &Content, prefix: &[u32]) -> bool {
    let mut changed = false;
    for (path, fs) in from {
        let mut p = prefix.to_vec();
        p.extend_from_slice(path);
        let slot = into.entry(p).or_default();
        for f in fs {
            changed |= slot.insert(*f);
        }
    }
    changed
}

/// The LLVM-level shape of a type: pointers are one type, signs are not kept.
fn shape(t: IrType) -> IrType {
    match t {
        IrType::Ref(_) => IrType::Ptr,
        IrType::Int { bits, .. } => IrType::Int { bits, signed: true },
        other => other,
    }
}

fn const_type(c: &Const) -> Option<IrType> {
    Some(match c {
        Const::Int(_, t) | Const::Float(_, t) | Const::Undef(t) | Const::Zero(t) => *t,
        Const::Bool(_) => IrType::Bool,
        Const::Null | Const::Str(_) => IrType::Ptr,
    })
}

fn value_type(f: &Function, v: &Value) -> Option<IrType> {
    match v {
        Value::Inst(id) => Some(f.insts[id.0 as usize].ty),
        Value::Param(i) => f.params.get(*i as usize).map(|p| p.ty),
        Value::Const(c) => const_type(c),
    }
}

struct Ctx<'m> {
    m: &'m Module,
    by_name: HashMap<&'m str, u32>,
    sums: Vec<Summary>,
}

/// Per-function state of one sweep.
struct Local {
    /// Memory: (root, field path) → functions.
    mem: BTreeMap<Root, Content>,
    /// Pointer-typed `alloca`s stored exactly once: the value stored
    /// (`None` once a second store is seen).
    single: HashMap<u32, Option<Value>>,
}

impl Local {
    fn new(f: &Function) -> Local {
        let mut single: HashMap<u32, Option<Value>> = HashMap::new();
        for inst in &f.insts {
            if let InstKind::Store { ptr: Value::Inst(sid), val } = &inst.kind {
                if let InstKind::Alloca { elem } = &f.insts[sid.0 as usize].kind {
                    if elem.is_pointer() {
                        single
                            .entry(sid.0)
                            .and_modify(|e| *e = None)
                            .or_insert_with(|| Some(val.clone()));
                    }
                }
            }
        }
        Local { mem: BTreeMap::new(), single }
    }
}

impl<'m> Ctx<'m> {
    /// The address `v` names, as a root and a field path, when it is known.
    fn addr(&self, f: &Function, local: &Local, v: &Value, depth: u32) -> Option<(Root, Vec<u32>)> {
        if depth > 32 {
            return None;
        }
        match v {
            Value::Param(i) => Some((Root::Param(*i), Vec::new())),
            Value::Inst(id) => match &f.insts[id.0 as usize].kind {
                InstKind::Alloca { .. } => Some((Root::Inst(id.0), Vec::new())),
                InstKind::FieldAddr { base, field, .. } => {
                    let (r, mut p) = self.addr(f, local, base, depth + 1)?;
                    p.push(*field);
                    Some((r, p))
                }
                InstKind::Cast {
                    kind: CastKind::Bitcast,
                    val,
                } => self.addr(f, local, val, depth + 1),
                // A pointer read from a slot that only ever holds one pointer
                // (a spilled `this` or parameter) is that pointer.
                InstKind::Load { ptr } => {
                    let src = match ptr {
                        Value::Inst(sid) => local.single.get(&sid.0).cloned().flatten(),
                        _ => None,
                    };
                    if let Some(src) = src {
                        if src != *v {
                            if let Some(a) = self.addr(f, local, &src, depth + 1) {
                                return Some(a);
                            }
                        }
                    }
                    Some((Root::Inst(id.0), Vec::new()))
                }
                _ => Some((Root::Inst(id.0), Vec::new())),
            },
            Value::Const(_) => None,
        }
    }

    fn read(local: &Local, root: Root, path: &[u32]) -> Content {
        let mut out = Content::new();
        if let Some(c) = local.mem.get(&root) {
            for (p, fs) in c.range(path.to_vec()..) {
                if !p.starts_with(path) {
                    break;
                }
                out.entry(p[path.len()..].to_vec()).or_default().extend(fs.iter().copied());
            }
        }
        out
    }

    fn val(&self, fi: usize, f: &Function, local: &Local, v: &Value, depth: u32) -> Content {
        let mut out = Content::new();
        if depth > 32 {
            return out;
        }
        match v {
            Value::Param(i) => {
                if let Some(c) = self.sums[fi].param_val.get(i) {
                    out = c.clone();
                }
            }
            Value::Const(_) => {}
            Value::Inst(id) => match &f.insts[id.0 as usize].kind {
                InstKind::GlobalAddr { name } => {
                    if let Some(&g) = self.by_name.get(name.as_str()) {
                        out.entry(Vec::new()).or_default().insert(g);
                    }
                }
                InstKind::Load { ptr } => {
                    if let Some((r, p)) = self.addr(f, local, ptr, 0) {
                        out = Self::read(local, r, &p);
                    }
                }
                InstKind::Cast { val, .. } => out = self.val(fi, f, local, val, depth + 1),
                InstKind::Select { a, b, .. } => {
                    out = self.val(fi, f, local, a, depth + 1);
                    merge(&mut out, &self.val(fi, f, local, b, depth + 1), &[]);
                }
                InstKind::Phi { incomings } => {
                    for (_, x) in incomings {
                        if x != v {
                            merge(&mut out, &self.val(fi, f, local, x, depth + 1), &[]);
                        }
                    }
                }
                InstKind::Call { callee, .. } => {
                    if let Some(&g) = self.by_name.get(callee.name.as_str()) {
                        out = self.sums[g as usize].ret.clone();
                    }
                }
                _ => {}
            },
        }
        out
    }

    /// One sweep over function `fi`: local memory to a fixpoint, then the
    /// facts it passes to its callees. Returns whether any summary grew.
    fn sweep(&mut self, fi: usize) -> (bool, Local) {
        let f = &self.m.funcs[fi];
        let mut local = Local::new(f);
        for (i, c) in &self.sums[fi].param_mem {
            local.mem.insert(Root::Param(*i), c.clone());
        }
        // Local fixpoint over stores (bounded: contents only grow).
        for _ in 0..8 {
            let mut changed = false;
            for inst in &f.insts {
                if let InstKind::Store { ptr, val } = &inst.kind {
                    let c = self.val(fi, f, &local, val, 0);
                    if c.is_empty() {
                        continue;
                    }
                    if let Some((r, p)) = self.addr(f, &local, ptr, 0) {
                        changed |= merge(local.mem.entry(r).or_default(), &c, &p);
                    }
                }
            }
            if !changed {
                break;
            }
        }
        // Facts for callees and for this function's own result.
        let mut grew = false;
        let mut updates: Vec<(u32, u32, Content, Content)> = Vec::new();
        for inst in &f.insts {
            if let InstKind::Call { callee, args } = &inst.kind {
                let Some(&g) = self.by_name.get(callee.name.as_str()) else { continue };
                for (ai, a) in args.iter().enumerate() {
                    let v = self.val(fi, f, &local, a, 0);
                    let mem = match self.addr(f, &local, a, 0) {
                        Some((r, p)) if value_type(f, a).is_some_and(|t| t.is_pointer()) => {
                            Self::read(&local, r, &p)
                        }
                        _ => Content::new(),
                    };
                    if !v.is_empty() || !mem.is_empty() {
                        updates.push((g, ai as u32, v, mem));
                    }
                }
            }
        }
        let mut ret = Content::new();
        for b in &f.blocks {
            if let crate::inst::Terminator::Ret(Some(v)) = &b.term {
                merge(&mut ret, &self.val(fi, f, &local, v, 0), &[]);
            }
        }
        grew |= merge(&mut self.sums[fi].ret, &ret, &[]);
        for (g, ai, v, mem) in updates {
            let s = &mut self.sums[g as usize];
            if !v.is_empty() {
                grew |= merge(s.param_val.entry(ai).or_default(), &v, &[]);
            }
            if !mem.is_empty() {
                grew |= merge(s.param_mem.entry(ai).or_default(), &mem, &[]);
            }
        }
        (grew, local)
    }
}

/// One line per call through a pointer that may reach a function of another
/// signature: ``in `caller`: calls `callee` through a function pointer as
/// `T`, but it is `U` ``.
pub fn mismatched_indirect_calls(m: &Module) -> Vec<String> {
    let has_indirect = |f: &Function| f.insts.iter().any(|i| matches!(i.kind, InstKind::CallIndirect { .. }));
    if !m.funcs.iter().any(has_indirect) {
        return Vec::new();
    }
    let mut cx = Ctx {
        m,
        by_name: m.funcs.iter().enumerate().map(|(i, f)| (f.name.as_str(), i as u32)).collect(),
        sums: (0..m.funcs.len()).map(|_| Summary::default()).collect(),
    };
    // Interprocedural fixpoint over the summaries; a few rounds settle the
    // shapes NewBF emits (a `$Func` passed down two or three calls).
    for _ in 0..6 {
        let mut grew = false;
        for fi in 0..m.funcs.len() {
            if m.funcs[fi].is_extern {
                continue;
            }
            grew |= cx.sweep(fi).0;
        }
        if !grew {
            break;
        }
    }
    // Every delegate type has `$Func`'s layout (N35: a delegate type argument
    // has a struct of its own, so that its elements keep their signature).
    let shape = |t: IrType| match shape(t) {
        IrType::Struct(id) if m.structs.get(id.0 as usize).is_some_and(|s| s.name.starts_with("$Func")) => {
            IrType::Struct(crate::ty::StructId(0))
        }
        t => t,
    };
    let mut out = Vec::new();
    for fi in 0..m.funcs.len() {
        let f = &m.funcs[fi];
        if f.is_extern || !has_indirect(f) {
            continue;
        }
        let (_, local) = cx.sweep(fi);
        for inst in &f.insts {
            let InstKind::CallIndirect { callee, args } = &inst.kind else { continue };
            let c = cx.val(fi, f, &local, callee, 0);
            let Some(fs) = c.get(&Vec::new()) else { continue };
            let want_args: Vec<Option<IrType>> = args.iter().map(|a| value_type(f, a).map(shape)).collect();
            let want = sig_text(inst.ty, &want_args);
            for g in fs {
                let gf = &m.funcs[*g as usize];
                let have_args: Vec<Option<IrType>> = gf.params.iter().map(|p| Some(shape(p.ty))).collect();
                let same_args = want_args.len() == have_args.len()
                    && want_args.iter().zip(&have_args).all(|(w, h)| w.is_none() || w == h);
                if !same_args || shape(inst.ty) != shape(gf.ret) {
                    out.push(format!(
                        "in `{}`: calls `{}` through a function pointer as `{}`, but it is `{}`",
                        f.name,
                        gf.name,
                        want,
                        sig_text(gf.ret, &have_args)
                    ));
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

fn sig_text(ret: IrType, args: &[Option<IrType>]) -> String {
    let a: Vec<String> = args.iter().map(|t| t.map_or("?".to_string(), |t| t.mnemonic())).collect();
    format!("{} ({})", ret.mnemonic(), a.join(", "))
}

#[cfg(test)]
mod tests {
    use super::mismatched_indirect_calls;
    use crate::{FunctionBuilder, IrType, Module, Param, Value};

    fn callee(m: &mut Module, ret: IrType) {
        let mut cal = FunctionBuilder::new("callee", vec![Param { name: None, ty: IrType::Ptr }], ret);
        if ret == IrType::Void {
            cal.ret(None);
        } else {
            cal.ret(Some(Value::int(7, ret)));
        }
        m.add_function(cal.finish());
    }

    /// A function stored to a slot and called back, in one function.
    fn local_module(ret: IrType) -> Module {
        let mut m = Module::new("t");
        callee(&mut m, ret);
        let mut fb = FunctionBuilder::new("caller", vec![], IrType::I32);
        let slot = fb.alloca(IrType::Ptr);
        let code = fb.global_addr("callee");
        fb.store(slot.clone(), code);
        let fp = fb.load(slot, IrType::Ptr);
        let r = fb.call_indirect(fp, vec![Value::Const(crate::Const::Null)], IrType::I32);
        fb.ret(Some(r));
        m.add_function(fb.finish());
        m
    }

    /// The pointer passed to a helper that calls it.
    fn passed_module(ret: IrType) -> Module {
        let mut m = Module::new("t");
        callee(&mut m, ret);
        let mut h = FunctionBuilder::new("helper", vec![Param { name: None, ty: IrType::Ptr }], IrType::I32);
        let r = h.call_indirect(Value::Param(0), vec![Value::Const(crate::Const::Null)], IrType::I32);
        h.ret(Some(r));
        m.add_function(h.finish());
        let mut fb = FunctionBuilder::new("caller", vec![], IrType::I32);
        let code = fb.global_addr("callee");
        let r = fb.call("helper", vec![code], IrType::I32);
        fb.ret(Some(r));
        m.add_function(fb.finish());
        m
    }

    #[test]
    fn void_callee_read_for_a_value_is_an_error() {
        let hits = mismatched_indirect_calls(&local_module(IrType::Void));
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert!(hits[0].contains("`caller`") && hits[0].contains("`callee`"), "{hits:?}");
        assert_eq!(mismatched_indirect_calls(&passed_module(IrType::Void)).len(), 1);
    }

    #[test]
    fn matching_callee_is_fine() {
        assert!(mismatched_indirect_calls(&local_module(IrType::I32)).is_empty());
        assert!(mismatched_indirect_calls(&passed_module(IrType::I32)).is_empty());
        // Signedness is not part of the LLVM type.
        assert!(mismatched_indirect_calls(&local_module(IrType::U32)).is_empty());
    }
}
