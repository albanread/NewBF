//! Functions, basic blocks, and an ergonomic builder.

use newbf_lexer::Span;

use crate::inst::*;
use crate::ty::{IrType, StructId};

/// A function parameter. `name` is for the report only; operands reference
/// parameters positionally as [`Value::Param`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Param {
    pub name: Option<String>,
    pub ty: IrType,
}

/// A basic block: a label, a straight-line list of instructions (by id),
/// and exactly one terminator.
#[derive(Clone, PartialEq, Debug)]
pub struct Block {
    pub label: String,
    pub insts: Vec<InstId>,
    pub term: Terminator,
    /// The source span current when the terminator was set (N10: the undef
    /// lint names the line of a `ret undef`).
    pub term_span: Option<Span>,
}

/// A function: signature, parameters, basic blocks, and a flat instruction
/// arena the blocks index into. `is_extern` marks a body-less declaration
/// (FFI import / not-yet-lowered).
#[derive(Clone, PartialEq, Debug)]
pub struct Function {
    pub name: String,
    pub params: Vec<Param>,
    pub ret: IrType,
    pub blocks: Vec<Block>,
    pub insts: Vec<InstData>,
    pub is_extern: bool,
}

impl Function {
    pub fn inst(&self, id: InstId) -> &InstData {
        &self.insts[id.0 as usize]
    }
    pub fn block(&self, id: BlockId) -> &Block {
        &self.blocks[id.0 as usize]
    }
}

/// Builds one [`Function`]. Starts with an `entry` block selected; emit
/// methods append to the current block and return the result [`Value`];
/// terminator methods close the current block.
pub struct FunctionBuilder {
    name: String,
    params: Vec<Param>,
    ret: IrType,
    blocks: Vec<Block>,
    insts: Vec<InstData>,
    current: BlockId,
    /// The span of the statement being lowered; stamped on every emitted
    /// instruction and terminator that has none of its own.
    cur_span: Option<Span>,
}

impl FunctionBuilder {
    /// N33: the address `v` was loaded from, when `v` is a `load`'s result.
    pub fn load_source(&self, v: &Value) -> Option<Value> {
        match v {
            Value::Inst(id) => match &self.insts.get(id.0 as usize)?.kind {
                InstKind::Load { ptr } => Some(ptr.clone()),
                _ => None,
            },
            _ => None,
        }
    }

    /// The type of the stack slot `v` is the address of, when `v` is one.
    pub fn alloca_elem(&self, v: &Value) -> Option<IrType> {
        match v {
            Value::Inst(id) => match &self.insts.get(id.0 as usize)?.kind {
                InstKind::Alloca { elem } => Some(*elem),
                _ => None,
            },
            _ => None,
        }
    }

    /// The callee's name when `v` is the result of a direct call.
    pub fn call_callee_of(&self, v: &Value) -> Option<&str> {
        match v {
            Value::Inst(id) => match &self.insts.get(id.0 as usize)?.kind {
                InstKind::Call { callee, .. } => Some(callee.name.as_str()),
                _ => None,
            },
            _ => None,
        }
    }

    /// The callee of the last instruction of the current block when it is a
    /// direct call.
    pub fn last_callee(&self) -> Option<&str> {
        let id = self.blocks[self.current.0 as usize].insts.last()?;
        match &self.insts[id.0 as usize].kind {
            InstKind::Call { callee, .. } => Some(callee.name.as_str()),
            _ => None,
        }
    }

    /// Takes back the last instruction of the current block (its result must
    /// not have been used).
    pub fn drop_last(&mut self) {
        self.blocks[self.current.0 as usize].insts.pop();
    }

    pub fn new(name: impl Into<String>, params: Vec<Param>, ret: IrType) -> Self {
        let entry = Block {
            label: "entry".to_string(),
            insts: Vec::new(),
            term: Terminator::Unreachable,
            term_span: None,
        };
        Self {
            name: name.into(),
            params,
            ret,
            blocks: vec![entry],
            insts: Vec::new(),
            current: BlockId(0),
            cur_span: None,
        }
    }

    pub fn entry(&self) -> BlockId {
        BlockId(0)
    }

    /// The function's (mangled) name. Used by sema to label heap-allocation
    /// sites (MS-T7: `<function> @ file:line`).
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn param(&self, i: u32) -> Value {
        Value::Param(i)
    }

    pub fn create_block(&mut self, label: impl Into<String>) -> BlockId {
        let id = BlockId(self.blocks.len() as u32);
        // Suffix with the block index so labels are unique within the
        // function (the lowerer reuses base names like `if.then`).
        let label = format!("{}{}", label.into(), id.0);
        self.blocks.push(Block {
            label,
            insts: Vec::new(),
            term: Terminator::Unreachable,
            term_span: None,
        });
        id
    }

    /// Set the span of the statement being lowered (returns the previous
    /// one so a nested lowering can restore it).
    pub fn set_cur_span(&mut self, span: Option<Span>) -> Option<Span> {
        std::mem::replace(&mut self.cur_span, span)
    }

    pub fn cur_span(&self) -> Option<Span> {
        self.cur_span
    }

    pub fn switch_to(&mut self, block: BlockId) {
        self.current = block;
    }

    /// N36: how many instructions the function has so far.
    pub fn inst_count(&self) -> usize {
        self.insts.len()
    }

    /// N42: what the instruction `id` is.
    pub fn inst_kind(&self, id: InstId) -> &InstKind {
        &self.insts[id.0 as usize].kind
    }

    /// N32: the number of blocks created so far.
    pub fn block_count(&self) -> usize {
        self.blocks.len()
    }

    /// N32: empty every block from index `start` on (instructions dropped,
    /// terminator `br target`): code lowered for an `[IgnoreErrors]` block
    /// that had errors, which never runs.
    pub fn discard_blocks_from(&mut self, start: usize, target: BlockId) {
        for b in self.blocks.iter_mut().skip(start) {
            b.insts.clear();
            b.term = Terminator::Br(target);
            b.term_span = None;
        }
    }

    pub fn current_block(&self) -> BlockId {
        self.current
    }

    // ── raw emit ────────────────────────────────────────────────────────

    fn emit(&mut self, kind: InstKind, ty: IrType, span: Option<Span>) -> Value {
        let id = InstId(self.insts.len() as u32);
        let span = span.or(self.cur_span);
        self.insts.push(InstData { kind, ty, span });
        self.blocks[self.current.0 as usize].insts.push(id);
        Value::Inst(id)
    }

    // ── instruction helpers ───────────────────────────────────────────────

    pub fn bin(&mut self, op: BinOp, lhs: Value, rhs: Value, ty: IrType) -> Value {
        self.emit(InstKind::Bin { op, lhs, rhs }, ty, None)
    }

    pub fn cmp(&mut self, pred: CmpPred, lhs: Value, rhs: Value) -> Value {
        self.emit(InstKind::Cmp { pred, lhs, rhs }, IrType::Bool, None)
    }

    pub fn cast(&mut self, kind: CastKind, val: Value, to: IrType) -> Value {
        self.emit(InstKind::Cast { kind, val }, to, None)
    }

    /// Allocates a stack slot for `elem`; result is a `ptr`.
    /// N14: every stack slot is allocated in the entry block, so it dominates
    /// every use (a slot made in a short-circuit operand's block is still
    /// valid after the join) and a slot made inside a loop is not re-made
    /// on each iteration.
    pub fn alloca(&mut self, elem: IrType) -> Value {
        self.emit_in_entry(InstKind::Alloca { elem }, IrType::Ptr)
    }

    /// Emit an instruction into the **entry block** (block 0), regardless of the
    /// currently-selected block. Instruction ids are arena-global, so the result
    /// is well-formed; appending to the entry block's `insts` list places the
    /// instruction *before* the entry terminator (the terminator is a separate
    /// field), so the entry block stays well-terminated. Because block 0 always
    /// executes first and dominates every other block, the result **dominates all
    /// uses** anywhere in the function — the property MS-T4's per-site
    /// null-guarded scope slots rely on.
    fn emit_in_entry(&mut self, kind: InstKind, ty: IrType) -> Value {
        let id = InstId(self.insts.len() as u32);
        self.insts.push(InstData { kind, ty, span: None });
        self.blocks[0].insts.push(id);
        Value::Inst(id)
    }

    /// Allocate a pointer-sized slot in the **entry block** and store `null` into
    /// it there, so the slot is null-initialized on *every* path to *every* exit
    /// (alloca does not zero memory). Returns the slot pointer (an entry-block
    /// value that dominates all blocks). Used for MS-T4 per-site null-guarded
    /// `scope` cleanup: a `scope` allocation inside an `if` branch stores its
    /// object pointer here when (and only when) the branch runs, and each exit
    /// edge frees it only if the slot is non-null.
    pub fn entry_null_slot(&mut self) -> Value {
        let slot = self.emit_in_entry(InstKind::Alloca { elem: IrType::Ptr }, IrType::Ptr);
        self.emit_in_entry(
            InstKind::Store {
                ptr: slot.clone(),
                val: Value::Const(Const::Null),
            },
            IrType::Void,
        );
        slot
    }

    /// N38: when `v` is a `phi` of texts (and `null`s, and more such), the same
    /// of the `String` objects of the literals.
    pub fn literal_phi(&mut self, v: &Value, ty: IrType) -> Option<Value> {
        let Value::Inst(id) = v else { return None };
        let InstKind::Phi { incomings } = &self.insts[id.0 as usize].kind else { return None };
        let incomings = incomings.clone();
        if !incomings.iter().all(|(_, v)| self.is_literal(v, 0)) {
            return None;
        }
        let of = incomings
            .into_iter()
            .map(|(b, v)| {
                let o = match &v {
                    Value::Const(Const::Str(s)) => {
                        self.emit_in_entry(InstKind::GlobalAddr { name: format!("{}{s}", crate::STR_LIT) }, IrType::Ptr)
                    }
                    Value::Const(_) => v,
                    _ => self.literal_phi(&v, ty)?,
                };
                Some((b, o))
            })
            .collect::<Option<Vec<_>>>()?;
        let new = InstId(self.insts.len() as u32);
        self.insts.push(InstData { kind: InstKind::Phi { incomings: of }, ty, span: self.insts[id.0 as usize].span });
        let b = self.blocks.iter_mut().rev().find(|b| b.insts.contains(id))?;
        let at = b.insts.iter().position(|i| i == id)?;
        b.insts.insert(at + 1, new);
        Some(Value::Inst(new))
    }

    fn is_literal(&self, v: &Value, depth: u32) -> bool {
        match v {
            Value::Const(Const::Str(_) | Const::Null) => true,
            Value::Inst(id) if depth < 8 => {
                matches!(&self.insts[id.0 as usize].kind, InstKind::Phi { incomings }
                    if incomings.iter().all(|(_, v)| self.is_literal(v, depth + 1)))
            }
            _ => false,
        }
    }

    pub fn load(&mut self, ptr: Value, ty: IrType) -> Value {
        self.emit(InstKind::Load { ptr }, ty, None)
    }

    pub fn store(&mut self, ptr: Value, val: Value) {
        self.emit(InstKind::Store { ptr, val }, IrType::Void, None);
    }

    /// Address of field `field` of the `Struct(struct_id)` that `ptr` points
    /// to; result is a `ptr` to that field.
    pub fn field_addr(&mut self, ptr: Value, struct_id: StructId, field: u32) -> Value {
        self.emit(
            InstKind::FieldAddr {
                base: ptr,
                struct_id,
                field,
            },
            IrType::Ptr,
            None,
        )
    }

    /// The ABI byte size of `struct_id` as an `i64` (for sizing allocations).
    pub fn size_of(&mut self, struct_id: StructId) -> Value {
        self.emit(InstKind::SizeOf { struct_id }, IrType::I64, None)
    }

    /// Address of element `index` of the typed pointer `base` (scaled by
    /// `sizeof(elem)`); result is a `ptr` to that element.
    pub fn elem_addr(&mut self, base: Value, elem: IrType, index: Value) -> Value {
        self.emit(InstKind::ElemAddr { base, elem, index }, IrType::Ptr, None)
    }

    pub fn call(&mut self, name: impl Into<String>, args: Vec<Value>, ret: IrType) -> Value {
        self.emit(
            InstKind::Call {
                callee: Callee { name: name.into() },
                args,
            },
            ret,
            None,
        )
    }

    /// Address of a named module global (e.g. a class vtable); result `ptr`.
    pub fn global_addr(&mut self, name: impl Into<String>) -> Value {
        self.emit(
            InstKind::GlobalAddr { name: name.into() },
            IrType::Ptr,
            None,
        )
    }

    /// Call a function-pointer value (a vtable slot) with `args`.
    pub fn call_indirect(&mut self, callee: Value, args: Vec<Value>, ret: IrType) -> Value {
        self.emit(InstKind::CallIndirect { callee, args }, ret, None)
    }

    /// The vtable base from a loaded `$header` value (a `%ClassVData*`): a
    /// struct-GEP into `%ClassVData` field 1 (the `[N x ptr]` vtable array).
    /// Result `ptr`. Vtable slot `k` is then `elem_addr(base, Ptr, k)`.
    pub fn vtable_base(&mut self, hdr: Value) -> Value {
        self.emit(InstKind::VtableBase { hdr }, IrType::Ptr, None)
    }

    /// The runtime type-id from an object's `$header`: `%ClassVData` field 0
    /// loaded as **i32**. `obj` is a `Ref(_)` heap instance (its field 0 is the
    /// `$header`). Result `I32`.
    pub fn load_type_id(&mut self, obj: Value) -> Value {
        self.emit(InstKind::LoadTypeId { obj }, IrType::I32, None)
    }

    /// N4: the destroy thunk from an object's `$header` (`%ClassVData` field
    /// 1, a `ptr`, `null` when the class has no destructor). Result `Ptr`.
    pub fn load_destroy(&mut self, obj: Value) -> Value {
        self.emit(InstKind::LoadDestroy { obj }, IrType::Ptr, None)
    }

    pub fn phi(&mut self, incomings: Vec<(BlockId, Value)>, ty: IrType) -> Value {
        self.emit(InstKind::Phi { incomings }, ty, None)
    }

    pub fn select(&mut self, cond: Value, a: Value, b: Value, ty: IrType) -> Value {
        self.emit(InstKind::Select { cond, a, b }, ty, None)
    }

    /// Emit a trap. `debug` selects a resumable breakpoint (`int3`) vs. a
    /// fatal illegal instruction (`ud2`). Yields no value.
    pub fn trap(&mut self, debug: bool) {
        self.emit(InstKind::Trap { debug }, IrType::Void, None);
    }

    /// Attach a source span to the most recently emitted instruction (for
    /// debug info / symbolicated stack dumps).
    pub fn set_span(&mut self, value: &Value, span: Span) {
        if let Value::Inst(id) = value {
            self.insts[id.0 as usize].span = Some(span);
        }
    }

    // ── terminators (close the current block) ─────────────────────────────

    /// The blocks that end in a `ret`.
    pub fn ret_blocks(&self) -> Vec<BlockId> {
        (0..self.blocks.len() as u32).map(BlockId).filter(|b| matches!(self.blocks[b.0 as usize].term, Terminator::Ret(_))).collect()
    }

    pub fn ret(&mut self, val: Option<Value>) {
        let b = &mut self.blocks[self.current.0 as usize];
        b.term = Terminator::Ret(val);
        b.term_span = self.cur_span;
    }

    pub fn br(&mut self, target: BlockId) {
        let b = &mut self.blocks[self.current.0 as usize];
        b.term = Terminator::Br(target);
        b.term_span = self.cur_span;
    }

    pub fn cond_br(&mut self, cond: Value, then: BlockId, els: BlockId) {
        let b = &mut self.blocks[self.current.0 as usize];
        b.term = Terminator::CondBr { cond, then, els };
        b.term_span = self.cur_span;
    }

    pub fn finish(self) -> Function {
        Function {
            name: self.name,
            params: self.params,
            ret: self.ret,
            blocks: self.blocks,
            insts: self.insts,
            is_extern: false,
        }
    }
}
