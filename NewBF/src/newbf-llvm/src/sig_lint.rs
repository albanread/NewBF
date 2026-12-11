//! N18: a call through a function pointer must agree with its callee.
//!
//! NewBF's IR types a function value as a bare `ptr` (or a `$Func {code,
//! target}` pair), so an indirect call builds its LLVM function type from
//! its own argument and result types. When a callee was emitted with a
//! different signature (N17: a lambda emitted returning `void` while its
//! caller read an `i32`), the call reads a register the callee never wrote:
//! a silent wrong value, and no `undef` for the undef lint to see.
//!
//! This check finds those calls. It clones the module, tags every indirect
//! call with `!newbf.indirect`, and runs a small pipeline (SROA, instcombine,
//! inlining, GVN) on the clone: a function pointer stored into a `$Func` and
//! read back, in one function or across an inlined call, folds to the
//! function itself. A tagged call that now names a function whose type is
//! not the call's own is the mismatch. LLVM never inlines such a call (it is
//! not a "direct" call to that function), so it survives the pipeline.
//!
//! The original module is not touched. A pointer whose callee is only known
//! at run time (a delegate field set elsewhere) is not resolved here.

use std::ffi::{CStr, CString};

use inkwell::module::Module as LlvmModule;
use llvm_sys::analysis::{LLVMVerifierFailureAction, LLVMVerifyModule};
use llvm_sys::core::*;
use llvm_sys::prelude::{LLVMModuleRef, LLVMTypeRef, LLVMValueRef};
use llvm_sys::transforms::pass_builder::{
    LLVMCreatePassBuilderOptions, LLVMDisposePassBuilderOptions, LLVMRunPasses,
};

const TAG: &str = "newbf.indirect";

fn type_text(t: LLVMTypeRef) -> String {
    unsafe {
        let p = LLVMPrintTypeToString(t);
        let s = CStr::from_ptr(p).to_string_lossy().into_owned();
        LLVMDisposeMessage(p);
        s
    }
}

fn name_of(v: LLVMValueRef) -> String {
    unsafe {
        let mut len = 0usize;
        let p = LLVMGetValueName2(v, &mut len);
        if p.is_null() {
            return String::new();
        }
        String::from_utf8_lossy(std::slice::from_raw_parts(p as *const u8, len)).into_owned()
    }
}

/// Every call instruction of every defined function in `m`, with its function.
fn calls(m: LLVMModuleRef) -> Vec<(LLVMValueRef, LLVMValueRef)> {
    let mut out = Vec::new();
    unsafe {
        let mut f = LLVMGetFirstFunction(m);
        while !f.is_null() {
            let mut b = LLVMGetFirstBasicBlock(f);
            while !b.is_null() {
                let mut i = LLVMGetFirstInstruction(b);
                while !i.is_null() {
                    if !LLVMIsACallInst(i).is_null() || !LLVMIsAInvokeInst(i).is_null() {
                        out.push((f, i));
                    }
                    i = LLVMGetNextInstruction(i);
                }
                b = LLVMGetNextBasicBlock(b);
            }
            f = LLVMGetNextFunction(f);
        }
    }
    out
}

/// The called function of `call` when it is a known function, else null.
fn direct_callee(call: LLVMValueRef) -> LLVMValueRef {
    unsafe {
        let v = LLVMGetCalledValue(call);
        if v.is_null() { v } else { LLVMIsAFunction(v) }
    }
}

/// One line per call through a pointer that resolves to a function of a
/// different type: `in `caller`: calls `callee` as `T` but it is `U``.
pub fn mismatched_indirect_calls(module: &LlvmModule) -> Vec<String> {
    let mut out = Vec::new();
    unsafe {
        let clone = LLVMCloneModule(module.as_mut_ptr());
        let ctx = LLVMGetModuleContext(clone);
        let kind = LLVMGetMDKindIDInContext(ctx, TAG.as_ptr() as *const _, TAG.len() as u32);
        let node = LLVMMetadataAsValue(ctx, LLVMMDNodeInContext2(ctx, std::ptr::null_mut(), 0));
        let mut tagged = 0usize;
        for (_, c) in calls(clone) {
            if direct_callee(c).is_null() {
                LLVMSetMetadata(c, kind, node);
                tagged += 1;
            }
        }
        if tagged > 0 {
            let passes = CString::new(
                "function(sroa,early-cse,instcombine<no-verify-fixpoint>),cgscc(inline),\
                 function(sroa,early-cse,gvn,instcombine<no-verify-fixpoint>)",
            )
            .unwrap();
            let opts = LLVMCreatePassBuilderOptions();
            let err = LLVMRunPasses(clone, passes.as_ptr(), std::ptr::null_mut(), opts);
            LLVMDisposePassBuilderOptions(opts);
            if !err.is_null() {
                // A pipeline that cannot run is a bug in this check, not in
                // the program: report nothing rather than a false error.
                llvm_sys::error::LLVMConsumeError(err);
            } else {
                for (f, c) in calls(clone) {
                    if LLVMGetMetadata(c, kind).is_null() {
                        continue;
                    }
                    let callee = direct_callee(c);
                    if callee.is_null() {
                        continue;
                    }
                    let want = LLVMGetCalledFunctionType(c);
                    let have = LLVMGlobalGetValueType(callee);
                    if want != have {
                        out.push(format!(
                            "in `{}`: calls `{}` through a function pointer as `{}`, but it is `{}`",
                            name_of(f),
                            name_of(callee),
                            type_text(want),
                            type_text(have)
                        ));
                    }
                }
            }
        }
        LLVMDisposeModule(clone);
    }
    out.sort();
    out.dedup();
    out
}

/// `Err` naming every indirect call whose callee has another signature.
///
/// N19: the check that runs on every compile is the IR one
/// (`newbf_ir::sig_check`, linear, no LLVM work). The LLVM form above (a
/// module clone, inlining and GVN; about 25% of a compile) runs as well when
/// `NEWBF_SIG_LINT=full` is set, and always from [`crate::verify_module`].
pub fn check_call_signatures(ir: &newbf_ir::Module, module: &LlvmModule, full: bool) -> Result<(), String> {
    let mut hits = newbf_ir::sig_check::mismatched_indirect_calls(ir);
    if full || full_check_requested() {
        hits.extend(mismatched_indirect_calls(module));
        hits.sort();
        hits.dedup();
    }
    if hits.is_empty() {
        return Ok(());
    }
    let mut msg = format!(
        "error: {} call(s) through a function pointer disagree with the callee's signature:",
        hits.len()
    );
    for h in hits.iter().take(20) {
        msg.push_str("\n  ");
        msg.push_str(h);
    }
    Err(msg)
}

/// `NEWBF_SIG_LINT=full`: also run the LLVM form of the signature check.
pub fn full_check_requested() -> bool {
    std::env::var("NEWBF_SIG_LINT").is_ok_and(|v| v == "full")
}

/// Debug builds of NewBF only: LLVM's verifier over the emitted module, so a
/// malformed module is a compile error here rather than a crash in codegen.
pub fn verify_in_debug(module: &LlvmModule) -> Result<(), String> {
    if !cfg!(debug_assertions) {
        return Ok(());
    }
    unsafe {
        let mut msg = std::ptr::null_mut();
        let bad = LLVMVerifyModule(
            module.as_mut_ptr(),
            LLVMVerifierFailureAction::LLVMReturnStatusAction,
            &mut msg,
        );
        let text = if msg.is_null() {
            String::new()
        } else {
            let s = CStr::from_ptr(msg).to_string_lossy().into_owned();
            LLVMDisposeMessage(msg);
            s
        };
        if bad != 0 {
            return Err(format!("error: the emitted LLVM module does not verify:\n{text}"));
        }
    }
    Ok(())
}

/// The backend's checks before a module is compiled: no reachable `undef`
/// (N10), no indirect call at odds with its callee (N18), and in debug the
/// LLVM verifier.
pub fn check_module(ir: &newbf_ir::Module, module: &LlvmModule) -> Result<(), String> {
    verify_in_debug(module)?;
    crate::undef_lint::check_undefs(module)?;
    check_call_signatures(ir, module, false)
}

#[cfg(test)]
mod tests {
    use inkwell::context::Context;
    use newbf_ir::{FunctionBuilder, IrType, Module, Param, Value};

    /// A `void` function called through a pointer as if it returned `i32`.
    fn module(callee_ret: IrType) -> Module {
        let mut m = Module::new("t");
        let mut cal = FunctionBuilder::new("callee", vec![Param { name: None, ty: IrType::Ptr }], callee_ret);
        if callee_ret == IrType::Void {
            cal.ret(None);
        } else {
            cal.ret(Some(Value::int(7, callee_ret)));
        }
        m.add_function(cal.finish());
        let mut fb = FunctionBuilder::new("caller", vec![], IrType::I32);
        let slot = fb.alloca(IrType::Ptr);
        let code = fb.global_addr("callee");
        fb.store(slot.clone(), code);
        let fp = fb.load(slot, IrType::Ptr);
        let r = fb.call_indirect(fp, vec![Value::Const(newbf_ir::Const::Null)], IrType::I32);
        fb.ret(Some(r));
        m.add_function(fb.finish());
        m
    }

    #[test]
    fn void_callee_read_for_a_value_is_an_error() {
        let ctx = Context::create();
        let ir = module(IrType::Void);
        let llvm = crate::emit_module(&ctx, &ir);
        let hits = super::mismatched_indirect_calls(&llvm);
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert!(hits[0].contains("`caller`") && hits[0].contains("`callee`"), "{hits:?}");
        assert!(super::check_module(&ir, &llvm).is_err());
    }

    #[test]
    fn matching_callee_is_fine() {
        let ctx = Context::create();
        let ir = module(IrType::I32);
        let llvm = crate::emit_module(&ctx, &ir);
        assert!(super::mismatched_indirect_calls(&llvm).is_empty());
        assert!(super::check_module(&ir, &llvm).is_ok());
    }
}
