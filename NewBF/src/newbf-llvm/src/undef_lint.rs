//! N10: the `undef` lint over LLVM IR, after codegen and before optimisation.
//!
//! The IR-level lint (`newbf_ir::undef_uses`) sees the `undef`s sema writes.
//! This one is the backstop for the ones the backend makes itself (a typed
//! `undef` where an operand could not be resolved). Any `undef`/`poison`
//! operand of an instruction in a reachable block is reported, except the
//! aggregate operand of an `insertvalue` (building a struct field by field
//! from `undef` is the normal pattern; every field read is then defined) and
//! a phi incoming from an unreachable predecessor.

use std::collections::HashSet;
use std::ffi::CStr;

use inkwell::module::Module as LlvmModule;
use inkwell::values::{AsValueRef, InstructionOpcode};
use llvm_sys::core::{
    LLVMBasicBlockAsValue, LLVMDisposeMessage, LLVMGetIncomingBlock, LLVMGetNumOperands,
    LLVMGetNumSuccessors, LLVMGetOperand, LLVMGetSuccessor, LLVMIsUndef, LLVMPrintValueToString,
};
use llvm_sys::prelude::LLVMValueRef;

fn text_of(v: LLVMValueRef) -> String {
    unsafe {
        let p = LLVMPrintValueToString(v);
        let s = CStr::from_ptr(p).to_string_lossy().trim().to_string();
        LLVMDisposeMessage(p);
        s
    }
}

/// One line per reachable `undef` operand: `in `func`: <instruction>`.
pub fn undef_operands(module: &LlvmModule) -> Vec<String> {
    let mut out = Vec::new();
    for f in module.get_functions() {
        let blocks = f.get_basic_blocks();
        let Some(entry) = blocks.first() else { continue };
        // Reachable blocks, by their value ref.
        let mut seen: HashSet<LLVMValueRef> = HashSet::new();
        let mut stack = vec![*entry];
        while let Some(b) = stack.pop() {
            let bv = unsafe { LLVMBasicBlockAsValue(b.as_mut_ptr()) };
            if !seen.insert(bv) {
                continue;
            }
            if let Some(t) = b.get_terminator() {
                let n = unsafe { LLVMGetNumSuccessors(t.as_value_ref()) };
                for i in 0..n {
                    let s = unsafe { LLVMGetSuccessor(t.as_value_ref(), i) };
                    if let Some(bb) = unsafe { inkwell::basic_block::BasicBlock::new(s) } {
                        stack.push(bb);
                    }
                }
            }
        }
        let fname = f.get_name().to_string_lossy().into_owned();
        for b in &blocks {
            let bv = unsafe { LLVMBasicBlockAsValue(b.as_mut_ptr()) };
            if !seen.contains(&bv) {
                continue;
            }
            for inst in b.get_instructions() {
                let op = inst.get_opcode();
                let iv = inst.as_value_ref();
                let n = unsafe { LLVMGetNumOperands(iv) };
                for i in 0..n as u32 {
                    if op == InstructionOpcode::InsertValue && i == 0 {
                        continue;
                    }
                    let v = unsafe { LLVMGetOperand(iv, i) };
                    if v.is_null() || unsafe { LLVMIsUndef(v) } == 0 {
                        continue;
                    }
                    if op == InstructionOpcode::Phi {
                        let pred = unsafe { LLVMGetIncomingBlock(iv, i) };
                        let pv = unsafe { LLVMBasicBlockAsValue(pred) };
                        if !seen.contains(&pv) {
                            continue;
                        }
                    }
                    out.push(format!("in `{fname}`: {}", text_of(iv)));
                    break;
                }
            }
        }
    }
    out
}

/// `Err` listing every reachable `undef` operand in `module`.
pub fn check_undefs(module: &LlvmModule) -> Result<(), String> {
    let hits = undef_operands(module);
    if hits.is_empty() {
        return Ok(());
    }
    let mut msg = format!(
        "error: {} undefined value(s) reach code after LLVM codegen:",
        hits.len()
    );
    for h in hits.iter().take(20) {
        msg.push_str("\n  ");
        msg.push_str(h);
    }
    Err(msg)
}

#[cfg(test)]
mod tests {
    use inkwell::context::Context;
    use newbf_ir::{Const, FunctionBuilder, IrType, Module, Param, Value};

    #[test]
    fn backend_lint_flags_reachable_undef_store() {
        let mut m = Module::new("t");
        let mut fb = FunctionBuilder::new("f", vec![Param { name: None, ty: IrType::Ptr }], IrType::Void);
        fb.store(fb.param(0), Value::Const(Const::Undef(IrType::I32)));
        fb.ret(None);
        m.add_function(fb.finish());
        let ctx = Context::create();
        let llvm = crate::emit_module(&ctx, &m);
        let hits = super::undef_operands(&llvm);
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert!(hits[0].contains("store i32 undef"), "{hits:?}");
        assert!(crate::verify_module(&m).is_err());
    }
}
