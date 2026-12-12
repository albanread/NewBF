//! ORCv2 LLJIT execution with a Win64-SEH-aware RTDyld object linking layer.
//!
//! inkwell builds the module; llvm-sys drives ORC. The JIT runs over
//! `RTDyldObjectLinkingLayer` (not JITLink) so it can reuse NewM2's
//! `RtlAddFunctionTable`-registering memory manager ([`crate::jit_mm`]) — the
//! gating requirement is that exceptions unwind through JIT'd frames.
//!
//! ## The corrected binding
//! llvm-sys 221's binding for
//! `LLVMOrcCreateRTDyldObjectLinkingLayerWithMCJITMemoryManagerLikeCallbacks`
//! is wrong: it omits the `CreateContextCtx` parameter and types the
//! `CreateContext` callback as returning `()` instead of `void*` (the real
//! LLVM 22 C API — verified against the installed `OrcEE.h` — returns the
//! context). Calling the llvm-sys binding would mis-pass arguments and crash,
//! so we declare a corrected `extern` below. (LLVM 22 also dropped
//! `LLVMOrcThreadSafeContextGetContext`, so the module is handed over by
//! transferring ownership of the inkwell context via
//! `…ThreadSafeContextFromLLVMContext`.)

use std::ffi::{CStr, CString, c_char, c_void};
use std::sync::Once;

use inkwell::context::Context;
use inkwell::targets::{InitializationConfig, Target};
use llvm_sys::core::LLVMGetModuleContext;
use llvm_sys::error::{LLVMDisposeErrorMessage, LLVMErrorRef, LLVMGetErrorMessage};
use llvm_sys::execution_engine::{
    LLVMMemoryManagerAllocateCodeSectionCallback, LLVMMemoryManagerAllocateDataSectionCallback,
    LLVMMemoryManagerDestroyCallback, LLVMMemoryManagerFinalizeMemoryCallback,
};
use llvm_sys::orc2::lljit::{
    LLVMOrcCreateLLJIT, LLVMOrcCreateLLJITBuilder, LLVMOrcDisposeLLJIT,
    LLVMOrcLLJITAddLLVMIRModule, LLVMOrcLLJITBuilderSetObjectLinkingLayerCreator,
    LLVMOrcLLJITGetGlobalPrefix, LLVMOrcLLJITGetMainJITDylib, LLVMOrcLLJITLookup,
    LLVMOrcLLJITMangleAndIntern, LLVMOrcLLJITRef,
};
use llvm_sys::orc2::{
    LLVMJITEvaluatedSymbol, LLVMJITSymbolFlags, LLVMOrcAbsoluteSymbols,
    LLVMOrcCreateDynamicLibrarySearchGeneratorForProcess,
    LLVMOrcCreateNewThreadSafeContextFromLLVMContext, LLVMOrcCreateNewThreadSafeModule,
    LLVMOrcCSymbolMapPair, LLVMOrcDefinitionGeneratorRef, LLVMOrcDisposeMaterializationUnit,
    LLVMOrcDisposeThreadSafeContext, LLVMOrcExecutionSessionRef, LLVMOrcExecutorAddress,
    LLVMOrcJITDylibAddGenerator, LLVMOrcJITDylibDefine, LLVMOrcObjectLayerRef,
};
use newbf_ir::Module as IrModule;

use crate::jit_mm;

// The corrected binding (see module docs). The alloc/finalize/destroy
// callback types from `execution_engine` already match the C header.
unsafe extern "C" {
    fn LLVMOrcCreateRTDyldObjectLinkingLayerWithMCJITMemoryManagerLikeCallbacks(
        ES: LLVMOrcExecutionSessionRef,
        CreateContextCtx: *mut c_void,
        CreateContext: extern "C" fn(*mut c_void) -> *mut c_void,
        NotifyTerminating: extern "C" fn(*mut c_void),
        AllocateCodeSection: LLVMMemoryManagerAllocateCodeSectionCallback,
        AllocateDataSection: LLVMMemoryManagerAllocateDataSectionCallback,
        FinalizeMemory: LLVMMemoryManagerFinalizeMemoryCallback,
        Destroy: LLVMMemoryManagerDestroyCallback,
    ) -> LLVMOrcObjectLayerRef;
}

/// Register the host target + asm printer once (required before LLJIT
/// detects the host machine).
fn init_target() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        Target::initialize_native(&InitializationConfig::default())
            .expect("LLVM native target init failed");
    });
}

/// LLJIT's object-linking-layer factory: build an RTDyld layer backed by our
/// SEH-registering memory manager. `ctx` is the `JitMm` pointer we threaded
/// through `SetObjectLinkingLayerCreator`, reused as the `CreateContextCtx`.
extern "C" fn obj_layer_creator(
    ctx: *mut c_void,
    es: LLVMOrcExecutionSessionRef,
    _triple: *const c_char,
) -> LLVMOrcObjectLayerRef {
    unsafe {
        LLVMOrcCreateRTDyldObjectLinkingLayerWithMCJITMemoryManagerLikeCallbacks(
            es,
            ctx,
            jit_mm::create_context,
            jit_mm::notify_terminating,
            jit_mm::allocate_code_section,
            jit_mm::allocate_data_section,
            jit_mm::finalize_memory,
            Some(jit_mm::destroy),
        )
    }
}

fn take_error(err: LLVMErrorRef) -> String {
    // LLVMGetErrorMessage consumes the error and yields an owned C string.
    unsafe {
        let cmsg = LLVMGetErrorMessage(err);
        let s = CStr::from_ptr(cmsg).to_string_lossy().into_owned();
        LLVMDisposeErrorMessage(cmsg);
        s
    }
}

/// N34: the functions of `ir` that `roots` can reach, read from NewBF's IR:
/// direct callees and `GlobalAddr` names, and for a class's `$cvdata` its
/// vtable entries and `$destroy` thunk. Only these get a body in the JIT's
/// LLVM module (the rest stay declarations); a reference the walk missed
/// shows as a body-less declaration after the LLVM-side prune and makes
/// [`jit_module`] emit the whole module instead, so the walk only has to be
/// right in the common case to save time, never to be correct.
pub fn ir_reachable<'a>(ir: &'a IrModule, roots: &[&str]) -> std::collections::HashSet<&'a str> {
    use std::collections::{HashMap, HashSet};
    let funcs: HashMap<&str, &newbf_ir::Function> =
        ir.funcs.iter().filter(|f| !f.is_extern).map(|f| (f.name.as_str(), f)).collect();
    let vtables: HashMap<&str, &newbf_ir::VtableDef> =
        ir.vtables.iter().map(|v| (v.name.as_str(), v)).collect();
    let mut seen: HashSet<&'a str> = HashSet::new();
    let mut work: Vec<&'a str> = Vec::new();
    let visit = |name: &str, seen: &mut HashSet<&'a str>, work: &mut Vec<&'a str>| {
        if let Some((&k, _)) = funcs.get_key_value(name)
            && seen.insert(k)
        {
            work.push(k);
        }
    };
    for r in roots {
        visit(r, &mut seen, &mut work);
    }
    let mut vt_seen: HashSet<&str> = HashSet::new();
    while let Some(name) = work.pop() {
        let f = funcs[name];
        for inst in &f.insts {
            let target = match &inst.kind {
                newbf_ir::InstKind::Call { callee, .. } => callee.name.as_str(),
                newbf_ir::InstKind::GlobalAddr { name } if name.starts_with(newbf_ir::STR_LIT) => newbf_ir::STR_LIT_CLASS,
                newbf_ir::InstKind::GlobalAddr { name } => name.as_str(),
                _ => continue,
            };
            if let Some(vt) = vtables.get(target) {
                if vt_seen.insert(vt.name.as_str()) {
                    for e in &vt.entries {
                        visit(e, &mut seen, &mut work);
                    }
                    if let Some(prefix) = vt.name.strip_suffix("$cvdata") {
                        visit(&format!("{prefix}$destroy"), &mut seen, &mut work);
                    }
                }
            } else {
                visit(target, &mut seen, &mut work);
            }
        }
    }
    seen
}

/// Lower `ir` for the JIT. Given `roots`, only what they reach is lowered and
/// kept (N27, N34; `NEWBF_NO_DCE=1` keeps everything); the checks (N10 undef
/// lint, signature check) see what is lowered. Without `roots`, the whole
/// module.
fn jit_module<'ctx>(
    ctx: &'ctx Context,
    ir: &IrModule,
    lint: bool,
    roots: Option<&[&str]>,
) -> Result<inkwell::module::Module<'ctx>, String> {
    let prune = roots.is_some() && std::env::var_os("NEWBF_NO_DCE").is_none();
    if prune {
        let t = std::time::Instant::now();
        let keep = ir_reachable(ir, roots.unwrap());
        newbf_ir::phase_time("  llvm: jit ir_reachable", t);
        let module = jit_module_with(ctx, ir, lint, roots, Some(&keep))?;
        // A function the IR walk missed is a declaration still referenced
        // after the prune: lower the whole module instead.
        let missed = module.get_functions().find(|f| {
            f.count_basic_blocks() == 0 && {
                let n = f.get_name().to_bytes();
                std::str::from_utf8(n).is_ok_and(|n| {
                    !keep.contains(n) && ir.funcs.iter().any(|g| !g.is_extern && g.name == n)
                })
            }
        });
        match missed {
            None => return Ok(module),
            Some(f) => {
                if std::env::var_os("NEWBF_TIME").is_some() {
                    eprintln!("[time]   llvm: jit prune missed {:?}; whole module", f.get_name());
                }
            }
        }
    }
    jit_module_with(ctx, ir, lint, roots, None)
}

fn jit_module_with<'ctx>(
    ctx: &'ctx Context,
    ir: &IrModule,
    lint: bool,
    roots: Option<&[&str]>,
    bodies: Option<&std::collections::HashSet<&str>>,
) -> Result<inkwell::module::Module<'ctx>, String> {
    let t = std::time::Instant::now();
    let module = crate::lower::emit_module_bodies(ctx, ir, bodies);
    newbf_ir::phase_time("  llvm: jit emit_module", t);
    // N10: a reachable `undef` operand is a compile error, not a value.
    if lint {
        let t = std::time::Instant::now();
        crate::sig_lint::check_module(ir, &module)?;
        newbf_ir::phase_time("  llvm: jit checks", t);
    }
    if let Some(roots) = roots
        && std::env::var_os("NEWBF_NO_DCE").is_none()
    {
        let t = std::time::Instant::now();
        let mut keep: Vec<&str> = roots.to_vec();
        keep.push("__newbf_alloc_sites");
        let tm = crate::aot::native_target_machine()?;
        crate::aot::drop_unreachable(&module, &keep, &tm)?;
        newbf_ir::phase_time("  llvm: jit drop_unreachable", t);
    }
    Ok(module)
}

/// N27: the names of the functions defined in the module
/// [`OrcJit::from_ir_entry`] would JIT for `ir` and `roots` (for tests and
/// reports; the same code path, without the JIT).
pub fn jit_defined_functions(ir: &IrModule, roots: &[&str]) -> Result<Vec<String>, String> {
    init_target();
    let ctx = Context::create();
    let module = jit_module(&ctx, ir, true, Some(roots))?;
    Ok(module
        .get_functions()
        .filter(|f| f.count_basic_blocks() > 0)
        .map(|f| f.get_name().to_string_lossy().into_owned())
        .collect())
}

/// A live ORC LLJIT instance holding one JIT'd module. Symbols stay callable
/// until this is dropped.
pub struct OrcJit {
    jit: LLVMOrcLLJITRef,
}

impl OrcJit {
    /// Lower `ir` to LLVM, JIT it under ORC + RTDyld with SEH registration,
    /// and return a handle whose symbols can be looked up and called.
    pub fn from_ir(ir: &IrModule) -> Result<OrcJit, String> {
        let rtdyld = cfg!(windows)
            || std::env::var_os("NEWBF_JIT_RTDYLD").is_some_and(|v| !v.is_empty() && v != "0");
        Self::from_ir_with(ir, rtdyld, true)
    }

    /// As [`Self::from_ir`], without the N10 undef lint: for the comptime
    /// emission sandbox, whose module is an intermediate round (calls to
    /// members not yet emitted lower to placeholders) and whose only entry
    /// point is the generators.
    pub fn from_ir_sandbox(ir: &IrModule) -> Result<OrcJit, String> {
        let rtdyld = cfg!(windows)
            || std::env::var_os("NEWBF_JIT_RTDYLD").is_some_and(|v| !v.is_empty() && v != "0");
        Self::from_ir_with(ir, rtdyld, false)
    }

    /// N34: as [`Self::from_ir_sandbox`], but only `roots` and what they reach
    /// are JIT-compiled (the comptime emission wrapper and the constant-fold
    /// wrapper reach a few functions; compiling the whole corlib for each was
    /// most of a comptime program's compile time).
    pub fn from_ir_sandbox_entry(ir: &IrModule, roots: &[&str]) -> Result<OrcJit, String> {
        let rtdyld = cfg!(windows)
            || std::env::var_os("NEWBF_JIT_RTDYLD").is_some_and(|v| !v.is_empty() && v != "0");
        Self::from_ir_inner(ir, rtdyld, false, Some(roots))
    }

    /// As [`Self::from_ir`], forcing the RTDyld object layer over `jit_mm`
    /// (the Windows path; on POSIX a fallback to JITLink).
    pub fn from_ir_rtdyld(ir: &IrModule) -> Result<OrcJit, String> {
        Self::from_ir_with(ir, true, true)
    }

    /// N27: as [`Self::from_ir`], but only `roots` (the entry function, e.g.
    /// `Program.Main`, and anything else the host will [`Self::lookup`]) and
    /// what they reach are JIT-compiled. Every compile lowers the whole
    /// corlib; compiling the functions a program never calls was most of a
    /// hello-sized run. NewBF's own undef lint and signature check have
    /// seen the whole program; the LLVM-side undef lint sees what is compiled
    /// (N34; the AOT path and the gate's `verify_module` run it over the
    /// whole module). `__newbf_alloc_sites` is always kept (the guard looks it up);
    /// the runtime seam (`corlib_seam_symbols`) is declarations, untouched.
    /// `NEWBF_NO_DCE=1` turns the pruning off.
    pub fn from_ir_entry(ir: &IrModule, roots: &[&str]) -> Result<OrcJit, String> {
        let rtdyld = cfg!(windows)
            || std::env::var_os("NEWBF_JIT_RTDYLD").is_some_and(|v| !v.is_empty() && v != "0");
        Self::from_ir_inner(ir, rtdyld, true, Some(roots))
    }

    fn from_ir_with(ir: &IrModule, use_rtdyld: bool, lint: bool) -> Result<OrcJit, String> {
        Self::from_ir_inner(ir, use_rtdyld, lint, None)
    }

    fn from_ir_inner(
        ir: &IrModule,
        use_rtdyld: bool,
        lint: bool,
        roots: Option<&[&str]>,
    ) -> Result<OrcJit, String> {
        init_target();

        // Build the module with inkwell, then transfer ownership of both the
        // module and its context to ORC (LLVM 22 dropped the API to read a
        // context back out of a fresh ThreadSafeContext, so we donate ours).
        let ctx = Context::create();
        let module = jit_module(&ctx, ir, lint, roots)?;
        let mod_raw = module.as_mut_ptr();
        let ctx_raw = unsafe { LLVMGetModuleContext(mod_raw) };
        std::mem::forget(module);
        std::mem::forget(ctx);

        let builder = unsafe { LLVMOrcCreateLLJITBuilder() };

        // Object linking layer. Windows: RTDyld + our SEH memory manager
        // (registers `.pdata`). POSIX: LLJIT's default — JITLink, with its own
        // MAP_JIT-aware memory manager and unwind registration (`__eh_frame`
        // *and* Mach-O `__compact_unwind`, which RTDyld cannot register, so a
        // panic could not unwind through JIT'd frames on Apple arm64). The
        // RTDyld path stays selectable on POSIX (`NEWBF_JIT_RTDYLD=1`, or
        // `from_ir_rtdyld`) as a fallback, over `jit_mm`'s mmap/mprotect MM.
        let mm_ctx = if use_rtdyld {
            let mm_ctx = jit_mm::new_context();
            unsafe {
                LLVMOrcLLJITBuilderSetObjectLinkingLayerCreator(builder, obj_layer_creator, mm_ctx);
            }
            mm_ctx
        } else {
            std::ptr::null_mut()
        };

        let mut jit: LLVMOrcLLJITRef = std::ptr::null_mut();
        let err = unsafe { LLVMOrcCreateLLJIT(&mut jit, builder) };
        if !err.is_null() {
            // CreateLLJIT consumes the builder even on failure. The layer
            // factory never ran, so free the orphaned MM context.
            if !mm_ctx.is_null() {
                jit_mm::notify_terminating(mm_ctx);
            }
            return Err(format!("LLJIT creation failed: {}", take_error(err)));
        }

        // Resolve external symbols from the host process — Win32 exports from
        // loaded DLLs (kernel32 et al.), runtime helpers, comptime callbacks.
        // This is what lets JIT'd code call the Windows API directly: ORC's
        // idiomatic equivalent of MCJIT's LLVMAddGlobalMapping, and simpler —
        // no per-symbol binding, the generator resolves on demand at lookup.
        let jd = unsafe { LLVMOrcLLJITGetMainJITDylib(jit) };
        unsafe {
            let prefix = LLVMOrcLLJITGetGlobalPrefix(jit);
            let mut generator: LLVMOrcDefinitionGeneratorRef = std::ptr::null_mut();
            let gerr = LLVMOrcCreateDynamicLibrarySearchGeneratorForProcess(
                &mut generator,
                prefix,
                None,
                std::ptr::null_mut(),
            );
            if gerr.is_null() {
                LLVMOrcJITDylibAddGenerator(jd, generator);
            } else {
                // Non-fatal: without it, only module-internal symbols resolve.
                let _ = take_error(gerr);
            }
        }

        // Take ownership of the LLJIT now so `add_absolute_symbol` can run and
        // so any early return below disposes the JIT via `Drop`. (The donated
        // module/context raw pointers are not yet wrapped into a ThreadSafeModule
        // here; on the registration error path they leak — an error-only path.)
        let jit_obj = OrcJit { jit };

        // A0 (memory-safety.md §5): register the host-EXE Rust runtime helpers
        // as ORC absolute symbols **before** the IR module is added, so the
        // renamed alloc path (MS-T2) and the comptime/driver hosts all resolve
        // `newbf_alloc`/`newbf_free`/`newbf_install_crash_handler` through this
        // one seam. These are NOT PE exports, so the process generator above
        // cannot find them; absolute definitions in the JITDylib win over the
        // (on-demand) generator, so there is no duplicate-definition error.
        // Additive for MS-T0: existing IR still calls malloc/free, so these
        // symbols are defined-but-unused until the rename.
        // Cast through `*const ()` (a fn item -> integer cast directly is a
        // lint; the pointer hop is the canonical fix).
        jit_obj.add_absolute_symbol(
            "newbf_alloc",
            newbf_runtime::newbf_alloc as *const () as usize,
        )?;
        jit_obj.add_absolute_symbol(
            "newbf_free",
            newbf_runtime::newbf_free as *const () as usize,
        )?;
        jit_obj.add_absolute_symbol(
            "newbf_console_write",
            newbf_runtime::newbf_console_write as *const () as usize,
        )?;
        // N7: the corlib's runtime seam beyond console output (number text,
        // console input, files) — every OS call stays inside newbf-runtime.
        for (name, addr) in newbf_runtime::corlib_seam_symbols() {
            jit_obj.add_absolute_symbol(name, addr)?;
        }
        jit_obj.add_absolute_symbol(
            "newbf_install_crash_handler",
            newbf_runtime::newbf_install_crash_handler as *const () as usize,
        )?;

        // Wrap the donated context + module and hand the module to the JIT.
        let tsc = unsafe { LLVMOrcCreateNewThreadSafeContextFromLLVMContext(ctx_raw) };
        let tsm = unsafe { LLVMOrcCreateNewThreadSafeModule(mod_raw, tsc) };
        // The ThreadSafeModule keeps its own reference to the context's data.
        unsafe { LLVMOrcDisposeThreadSafeContext(tsc) };

        let err = unsafe { LLVMOrcLLJITAddLLVMIRModule(jit_obj.jit, jd, tsm) };
        if !err.is_null() {
            let msg = take_error(err);
            // `jit_obj`'s Drop disposes the LLJIT.
            return Err(format!("adding module failed: {msg}"));
        }

        Ok(jit_obj)
    }

    /// Define `name` in the main JITDylib as an **ORC absolute symbol** bound
    /// to host address `addr`. This is how JIT'd code calls a Rust `fn` living
    /// in the host EXE (e.g. `newbf_alloc`) — those are *not* PE exports, so the
    /// process-search generator (which resolves CRT/Win32 via `GetProcAddress`)
    /// cannot find them. Absolute symbols define the name directly, so it
    /// resolves regardless of which host links it (memory-safety.md §A0).
    ///
    /// The name is mangled+interned with the JIT's own mangler
    /// (`LLVMOrcLLJITMangleAndIntern`) so it matches exactly the name JIT'd IR
    /// looks up — sidestepping the platform global-prefix question by
    /// construction. Since the symbol is *defined* in the JITDylib, it wins over
    /// the on-demand process generator (which is only consulted for names not
    /// already present), so there is no duplicate-definition error.
    ///
    /// Register **before** adding the IR module (and re-registering the same
    /// name later would fail with a duplicate-definition error). Idempotency is
    /// the caller's responsibility — call once per name per JIT instance.
    pub fn add_absolute_symbol(&self, name: &str, addr: usize) -> Result<(), String> {
        let cname = CString::new(name).map_err(|_| format!("symbol name has NUL: {name:?}"))?;

        // Mangle+intern under the JIT's own scheme. This returns a *retained*
        // pool entry; `LLVMOrcAbsoluteSymbols` takes ownership of that ref (it
        // is consumed into the MaterializationUnit), so we must not release it
        // ourselves on the success path.
        let interned = unsafe { LLVMOrcLLJITMangleAndIntern(self.jit, cname.as_ptr()) };
        if interned.is_null() {
            return Err(format!("interning symbol failed: {name}"));
        }

        // One (name -> evaluated address) pair. `Exported | Callable` so the
        // symbol is visible to lookups and treated as a code address.
        let mut pairs = [LLVMOrcCSymbolMapPair {
            Name: interned,
            Sym: LLVMJITEvaluatedSymbol {
                Address: addr as LLVMOrcExecutorAddress,
                Flags: LLVMJITSymbolFlags {
                    GenericFlags: 0b101, // Exported (1) | Callable (4)
                    TargetFlags: 0,
                },
            },
        }];

        // AbsoluteSymbols consumes the interned name ref(s) and yields an MU.
        let mu = unsafe { LLVMOrcAbsoluteSymbols(pairs.as_mut_ptr(), pairs.len()) };
        if mu.is_null() {
            // The name ref was *not* consumed (no MU produced); but llvm-sys
            // does not expose a release of the entry here without an MU, and a
            // null MU from AbsoluteSymbols is a hard internal failure. Report.
            return Err(format!("AbsoluteSymbols returned null for {name}"));
        }

        let jd = unsafe { LLVMOrcLLJITGetMainJITDylib(self.jit) };
        // Define consumes the MU on success; on error the MU is NOT consumed,
        // so dispose it before returning.
        let err = unsafe { LLVMOrcJITDylibDefine(jd, mu) };
        if !err.is_null() {
            let msg = take_error(err);
            unsafe { LLVMOrcDisposeMaterializationUnit(mu) };
            return Err(format!("defining {name} failed: {msg}"));
        }
        Ok(())
    }

    /// Look up a JIT'd symbol's address (0 / `None` if unresolved). ORC
    /// applies the target's name mangling internally, so pass the plain name.
    pub fn lookup(&self, name: &str) -> Option<u64> {
        let cname = CString::new(name).ok()?;
        let mut addr: LLVMOrcExecutorAddress = 0;
        let err = unsafe { LLVMOrcLLJITLookup(self.jit, &mut addr, cname.as_ptr()) };
        if !err.is_null() {
            // Consume + discard the not-found error.
            let _e = take_error(err);
            if std::env::var_os("NEWBF_JIT_DEBUG").is_some() { eprintln!("jit lookup {name}: {_e}"); }
            return None;
        }
        (addr != 0).then_some(addr)
    }
}

impl Drop for OrcJit {
    fn drop(&mut self) {
        if !self.jit.is_null() {
            // Disposing the LLJIT tears down the object layer, which calls
            // our NotifyTerminating to free the MM context.
            unsafe {
                let _ = LLVMOrcDisposeLLJIT(self.jit);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::OrcJit;
    use newbf_ir::{BinOp, FunctionBuilder, IrType, Module as IrModule, Param};

    /// Milestone 1: ORC + RTDyld + the SEH memory manager actually execute a
    /// JIT'd function and return the right value.
    #[test]
    fn jit_executes_add() {
        // i64 add(i64 a, i64 b) => a + b;
        let mut f = FunctionBuilder::new(
            "add",
            vec![
                Param {
                    name: Some("a".into()),
                    ty: IrType::I64,
                },
                Param {
                    name: Some("b".into()),
                    ty: IrType::I64,
                },
            ],
            IrType::I64,
        );
        let (a, b) = (f.param(0), f.param(1));
        let s = f.bin(BinOp::Add, a, b, IrType::I64);
        f.ret(Some(s));
        let mut m = IrModule::new("jit_add");
        m.add_function(f.finish());

        let jit = OrcJit::from_ir(&m).expect("jit builds");
        let addr = jit.lookup("add").expect("add resolves");
        let add: extern "C" fn(i64, i64) -> i64 = unsafe { std::mem::transmute(addr) };
        assert_eq!(add(3, 4), 7);
        assert_eq!(add(-10, 32), 22);
    }

    /// MS-T0 — the load-bearing seam proof. JIT'd code calls
    /// `newbf_alloc(16, -1, 0)` (a Rust `fn` in `newbf-runtime`, a host-EXE
    /// symbol that is NOT a PE export), writes+reads the buffer to prove it is
    /// real memory, then calls `newbf_free(p)`. `OrcJit::from_ir` registers
    /// these as ORC absolute symbols, so they resolve through that seam rather
    /// than the process-search generator (which could never find them). Running
    /// fault-free + returning the non-null check (1) proves the seam works.
    #[test]
    fn jit_resolves_host_runtime_alloc_thunks() {
        use newbf_ir::{CastKind, CmpPred, Value};

        // i32 alloc_roundtrip():
        //   p = newbf_alloc(16, -1, 0);
        //   *(i64*)p = 0xCAFEBABE;          // prove p is writable real memory
        //   ok = (*(i64*)p == 0xCAFEBABE) && (p != null);
        //   newbf_free(p);
        //   return (i32)ok;                 // 1 on success
        let mut m = IrModule::new("jit_alloc_seam");
        m.declare_extern(
            "newbf_alloc",
            vec![
                Param { name: None, ty: IrType::I64 },
                Param { name: None, ty: IrType::I32 },
                Param { name: None, ty: IrType::I32 },
            ],
            IrType::Ptr,
        );
        m.declare_extern(
            "newbf_free",
            vec![Param { name: None, ty: IrType::Ptr }],
            IrType::Void,
        );

        let mut f = FunctionBuilder::new("alloc_roundtrip", vec![], IrType::I32);
        let p = f.call(
            "newbf_alloc",
            vec![
                Value::int(16, IrType::I64),
                Value::int(-1, IrType::I32),
                Value::int(0, IrType::I32),
            ],
            IrType::Ptr,
        );
        let sentinel = Value::int(0xCAFE_BABE, IrType::I64);
        f.store(p.clone(), sentinel.clone());
        let readback = f.load(p.clone(), IrType::I64);
        let val_ok = f.cmp(CmpPred::Eq, readback, sentinel);
        let non_null = f.cmp(CmpPred::Ne, p.clone(), Value::Const(newbf_ir::Const::Null));
        let ok = f.bin(BinOp::And, val_ok, non_null, IrType::Bool);
        // Free *before* widening so the buffer is released while still valid.
        f.call("newbf_free", vec![p], IrType::Void);
        let ret = f.cast(CastKind::ZExt, ok, IrType::I32);
        f.ret(Some(ret));
        m.add_function(f.finish());

        let jit = OrcJit::from_ir(&m).expect("jit builds (seam registers absolute symbols)");
        let addr = jit
            .lookup("alloc_roundtrip")
            .expect("alloc_roundtrip resolves");
        let run: extern "C" fn() -> i32 = unsafe { std::mem::transmute(addr) };
        // Runs fault-free (the host Rust thunks resolved) and the allocation
        // round-tripped a value through real heap memory.
        assert_eq!(run(), 1, "alloc/free round-trip via the absolute-symbol seam");
    }

    /// `add_absolute_symbol` resolves an arbitrary host address by name — the
    /// generic mechanism CB-T2 reuses for `__newbf_ct_emit`. JIT a function
    /// that calls a host `extern "C" fn() -> i32` bound under a custom name.
    #[test]
    fn add_absolute_symbol_binds_a_named_host_fn() {
        use newbf_ir::Value;

        extern "C" fn host_answer() -> i32 {
            42
        }

        let mut m = IrModule::new("jit_named_host_fn");
        m.declare_extern("ct_probe", vec![], IrType::I32);
        let mut f = FunctionBuilder::new("call_probe", vec![], IrType::I32);
        let r = f.call("ct_probe", vec![] as Vec<Value>, IrType::I32);
        f.ret(Some(r));
        m.add_function(f.finish());

        let jit = OrcJit::from_ir(&m).expect("jit builds");
        // Register the custom symbol BEFORE looking up the entry that calls it.
        jit.add_absolute_symbol("ct_probe", host_answer as *const () as usize)
            .expect("absolute symbol defines");
        let addr = jit.lookup("call_probe").expect("call_probe resolves");
        let run: extern "C" fn() -> i32 = unsafe { std::mem::transmute(addr) };
        assert_eq!(run(), 42, "JIT'd code calls the named host fn");
    }

    /// The compiler autogenerates a real Win32 call. JIT a function that calls
    /// `GetCurrentProcessId` (kernel32 — always loaded), declared with the
    /// oracle's signature and resolved via the ORC process search generator,
    /// and confirm it returns this very process's id. This is the JIT half of
    /// "call the Windows API directly" — no thunk table, no AddGlobalMapping.
    // Truly Windows-only (kernel32); `jit_calls_a_libc_function` is the POSIX twin.
    #[cfg(windows)]
    #[test]
    fn jit_calls_a_real_win32_function() {
        // extern u32 GetCurrentProcessId();  u32 pid() => GetCurrentProcessId();
        let mut m = IrModule::new("jit_win32");
        m.declare_extern("GetCurrentProcessId", vec![], IrType::U32);
        let mut f = FunctionBuilder::new("pid", vec![], IrType::U32);
        let r = f.call("GetCurrentProcessId", vec![], IrType::U32);
        f.ret(Some(r));
        m.add_function(f.finish());

        let jit = OrcJit::from_ir(&m).expect("jit builds");
        let addr = jit.lookup("pid").expect("pid resolves");
        let pid: extern "C" fn() -> u32 = unsafe { std::mem::transmute(addr) };
        assert_eq!(pid(), std::process::id());
    }

    /// A Rust panic raised in a host helper unwinds *through* a JIT'd frame
    /// back to `catch_unwind`. That needs the JIT'd code's unwind info
    /// registered with the platform unwinder (`.pdata` via
    /// `RtlAddFunctionTable` on Windows, `__eh_frame` via `__register_frame`
    /// on POSIX); without it the unwinder finds no FDE and aborts the process.
    #[test]
    fn panic_unwinds_through_jit_frames() {
        extern "C-unwind" fn host_panics() -> i32 {
            panic!("raised in a host helper");
        }
        let mut m = IrModule::new("jit_unwind");
        m.declare_extern("host_panics", vec![], IrType::I32);
        let mut f = FunctionBuilder::new("calls_host", vec![], IrType::I32);
        let r = f.call("host_panics", vec![], IrType::I32);
        f.ret(Some(r));
        m.add_function(f.finish());

        let jit = OrcJit::from_ir(&m).expect("jit builds");
        jit.add_absolute_symbol("host_panics", host_panics as *const () as usize)
            .expect("absolute symbol defines");
        let addr = jit.lookup("calls_host").expect("calls_host resolves");
        let run: extern "C-unwind" fn() -> i32 = unsafe { std::mem::transmute(addr) };
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let caught = std::panic::catch_unwind(|| run());
        std::panic::set_hook(prev);
        assert!(caught.is_err(), "the panic must reach catch_unwind through the JIT frame");
    }

    /// The RTDyld object layer over `jit_mm` (the Windows path) still links
    /// and runs code on POSIX: mmap'd, mprotect'd RX pages, I-cache flushed.
    #[test]
    fn rtdyld_layer_runs_code() {
        let mut f = FunctionBuilder::new("twice", vec![Param { name: None, ty: IrType::I64 }], IrType::I64);
        let a = f.param(0);
        let r = f.bin(BinOp::Add, a.clone(), a, IrType::I64);
        f.ret(Some(r));
        let mut m = IrModule::new("rtdyld");
        m.add_function(f.finish());
        let jit = OrcJit::from_ir_rtdyld(&m).expect("rtdyld jit builds");
        let addr = jit.lookup("twice").expect("twice resolves");
        let twice: extern "C" fn(i64) -> i64 = unsafe { std::mem::transmute(addr) };
        assert_eq!(twice(21), 42);
    }

    /// POSIX twin of `jit_calls_a_real_win32_function`: JIT'd code calls libc's
    /// `getpid` resolved through the ORC process search generator.
    #[cfg(unix)]
    #[test]
    fn jit_calls_a_libc_function() {
        let mut m = IrModule::new("jit_libc");
        m.declare_extern("getpid", vec![], IrType::I32);
        let mut f = FunctionBuilder::new("pid", vec![], IrType::I32);
        let r = f.call("getpid", vec![], IrType::I32);
        f.ret(Some(r));
        m.add_function(f.finish());

        let jit = OrcJit::from_ir(&m).expect("jit builds");
        let addr = jit.lookup("pid").expect("pid resolves");
        let pid: extern "C" fn() -> i32 = unsafe { std::mem::transmute(addr) };
        assert_eq!(pid() as u32, std::process::id());
    }

    /// Read the OS millisecond timer twice through JIT'd code, with a sleep
    /// between — the second read must have advanced. A *live, changing* value
    /// (unlike a constant pid) proves the JIT'd Win32 call really executes the
    /// kernel32 function each time, not a cached/constant-folded result.
    // Truly Windows-only: kernel32 GetTickCount.
    #[cfg(windows)]
    #[test]
    fn jit_reads_the_millisecond_timer() {
        // u32 tick() => GetTickCount();  (kernel32 — ms since boot, monotonic)
        let mut m = IrModule::new("jit_tick");
        m.declare_extern("GetTickCount", vec![], IrType::U32);
        let mut f = FunctionBuilder::new("tick", vec![], IrType::U32);
        let r = f.call("GetTickCount", vec![], IrType::U32);
        f.ret(Some(r));
        m.add_function(f.finish());

        let jit = OrcJit::from_ir(&m).expect("jit builds");
        let addr = jit.lookup("tick").expect("tick resolves");
        let tick: extern "C" fn() -> u32 = unsafe { std::mem::transmute(addr) };

        let t1 = tick();
        std::thread::sleep(std::time::Duration::from_millis(50));
        let t2 = tick();
        // GetTickCount's resolution is ~10–16 ms, so a 50 ms sleep must show a
        // plausible elapsed delta — not zero (constant) and not garbage.
        let dt = t2.wrapping_sub(t1);
        assert!(
            (10..10_000).contains(&dt),
            "implausible tick delta over a 50ms sleep: {dt} ms ({t1} -> {t2})"
        );
    }

    /// Milestone 2 (SEH foundation): a `debugtrap` lowered into JIT'd code
    /// raises `EXCEPTION_BREAKPOINT`, which a Vectored Exception Handler
    /// catches — with the faulting `Rip` inside the JIT'd function — and then
    /// resumes past. This proves Windows SEH delivery works for code running
    /// in JIT'd `VirtualAlloc` pages (the precondition for symbolicated stack
    /// dumps). `debugtrap` (int3, 1 byte) is resumable, so the handler steps
    /// over it and the function returns normally — no process abort.
    // Truly Windows-only: Vectored Exception Handler + x64 CONTEXT layout.
    #[cfg(windows)]
    #[test]
    fn debugtrap_in_jit_code_delivers_seh() {
        use std::ffi::c_void;
        use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

        const EXCEPTION_BREAKPOINT: u32 = 0x8000_0003;
        const EXCEPTION_CONTINUE_EXECUTION: i32 = -1;
        const EXCEPTION_CONTINUE_SEARCH: i32 = 0;
        // x64 CONTEXT.Rip offset (winnt.h).
        const RIP_OFFSET: usize = 0xF8;

        #[repr(C)]
        struct ExceptionRecord {
            exception_code: u32,
            exception_flags: u32,
            exception_record: *mut ExceptionRecord,
            exception_address: *mut c_void,
            // remaining fields unused
        }
        #[repr(C)]
        struct ExceptionPointers {
            exception_record: *mut ExceptionRecord,
            context_record: *mut c_void, // CONTEXT*, accessed by offset
        }

        unsafe extern "system" {
            fn AddVectoredExceptionHandler(
                First: u32,
                Handler: unsafe extern "system" fn(*mut ExceptionPointers) -> i32,
            ) -> *mut c_void;
            fn RemoveVectoredExceptionHandler(Handle: *mut c_void) -> u32;
        }

        static FIRED: AtomicBool = AtomicBool::new(false);
        static CODE: AtomicU32 = AtomicU32::new(0);
        static RIP: AtomicU64 = AtomicU64::new(0);

        unsafe extern "system" fn veh(info: *mut ExceptionPointers) -> i32 {
            unsafe {
                let rec = &*(*info).exception_record;
                if rec.exception_code != EXCEPTION_BREAKPOINT {
                    return EXCEPTION_CONTINUE_SEARCH;
                }
                let rip_ptr = ((*info).context_record as *mut u8).add(RIP_OFFSET) as *mut u64;
                CODE.store(rec.exception_code, Ordering::SeqCst);
                RIP.store(*rip_ptr, Ordering::SeqCst);
                FIRED.store(true, Ordering::SeqCst);
                // Step over the 1-byte int3 so execution resumes cleanly.
                *rip_ptr += 1;
                EXCEPTION_CONTINUE_EXECUTION
            }
        }

        // void boom() { debugtrap; return; }
        let mut f = FunctionBuilder::new("boom", vec![], IrType::Void);
        f.trap(true);
        f.ret(None);
        let mut m = IrModule::new("jit_trap");
        m.add_function(f.finish());

        let jit = OrcJit::from_ir(&m).expect("jit builds");
        let addr = jit.lookup("boom").expect("boom resolves");

        let handle = unsafe { AddVectoredExceptionHandler(1, veh) };
        assert!(!handle.is_null(), "VEH install failed");

        let boom: extern "C" fn() = unsafe { std::mem::transmute(addr) };
        boom(); // executes int3 → VEH catches + resumes → ret

        unsafe { RemoveVectoredExceptionHandler(handle) };

        assert!(FIRED.load(Ordering::SeqCst), "VEH did not fire");
        assert_eq!(CODE.load(Ordering::SeqCst), EXCEPTION_BREAKPOINT);
        let rip = RIP.load(Ordering::SeqCst);
        assert!(
            rip >= addr && rip < addr + 256,
            "faulting Rip {rip:#x} not inside JIT'd boom [{addr:#x}, {:#x})",
            addr + 256
        );
    }
}
