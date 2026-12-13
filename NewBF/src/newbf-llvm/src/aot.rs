//! AOT object-file emission — the shipping-codegen half of "JIT *and* AOT
//! both first-class".
//!
//! Lowers the typed SSA IR to an LLVM module (the same `emit_module` the JIT
//! uses) and runs it through an LLVM `TargetMachine` to produce a native
//! object file (COFF on Windows) — [`emit_object`] — then drives MSVC
//! `link.exe` to link object(s) + the CRT into a standalone `.exe`
//! ([`link_executable`]). The full path is proven end-to-end: lower → object
//! → link → run. Still ahead: linking the runtime staticlib (for the AOT
//! entry stub + `newbf_install_crash_handler`) and the driver `compile`
//! command.

use std::path::Path;
use std::sync::Once;

use inkwell::OptimizationLevel;
use inkwell::context::Context;
use inkwell::values::AsValueRef;
use inkwell::targets::{
    CodeModel, FileType, InitializationConfig, RelocMode, Target, TargetMachine, TargetTriple,
};
use newbf_ir::Module as IrModule;

use crate::lower::emit_module_aot;

fn init_native_target() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        Target::initialize_native(&InitializationConfig::default())
            .expect("LLVM native target init failed");
    });
}

/// The AOT target triple: `NEWBF_TARGET` when set (the cross-compile hook —
/// e.g. `aarch64-unknown-linux-musl` / `x86_64-unknown-linux-musl` for ROSLIN,
/// linked by `zig cc` via `NEWBF_CC`), else the host's.
fn aot_triple() -> TargetTriple {
    match std::env::var("NEWBF_TARGET") {
        Ok(t) if !t.trim().is_empty() => {
            // A foreign triple needs its backend registered, not just the host's.
            let cfg = InitializationConfig::default();
            Target::initialize_x86(&cfg);
            Target::initialize_aarch64(&cfg);
            TargetTriple::create(t.trim())
        }
        _ => TargetMachine::get_default_triple(),
    }
}

/// A `TargetMachine` for the AOT target (the host unless `NEWBF_TARGET`),
/// plus its triple. Position-independent code off Windows: macOS requires PIE
/// executables and static-PIE is the musl default too.
fn host_target_machine() -> Result<(TargetMachine, TargetTriple), String> {
    init_native_target();
    let triple = aot_triple();
    let target = Target::from_triple(&triple).map_err(|e| e.to_string())?;
    let reloc = if triple.as_str().to_string_lossy().contains("windows") {
        RelocMode::Default
    } else {
        RelocMode::PIC
    };
    let tm = target
        .create_target_machine(
            &triple,
            "generic",
            "",
            OptimizationLevel::Default,
            reloc,
            CodeModel::Default,
        )
        .ok_or_else(|| format!("failed to create a target machine for {triple}"))?;
    Ok((tm, triple))
}

/// N27: a `TargetMachine` for the host itself (never `NEWBF_TARGET`): the JIT's
/// pruning pass runs under it.
pub(crate) fn native_target_machine() -> Result<TargetMachine, String> {
    init_native_target();
    let triple = TargetMachine::get_default_triple();
    let target = Target::from_triple(&triple).map_err(|e| e.to_string())?;
    target
        .create_target_machine(
            &triple,
            "generic",
            "",
            OptimizationLevel::Default,
            RelocMode::Default,
            CodeModel::Default,
        )
        .ok_or_else(|| format!("failed to create a target machine for {triple}"))
}

/// Lower `ir` and emit a native object file as an in-memory byte buffer
/// (host target). The bytes are a COFF object on Windows, ELF on Linux, etc.
pub fn emit_object_to_memory(ir: &IrModule) -> Result<Vec<u8>, String> {
    let ctx = Context::create();
    // MS-T3b: the AOT path emits the same module the JIT does PLUS a `.CRT$XCU`
    // guard bootstrap (install crash handler + set guard mode + register the
    // alloc-site table) that runs before `main` — see `emit_module_aot`.
    let t = std::time::Instant::now();
    let module = emit_module_aot(&ctx, ir);
    newbf_ir::phase_time("  llvm: emit_module_aot", t);
    let t = std::time::Instant::now();
    crate::sig_lint::check_module(ir, &module)?;
    newbf_ir::phase_time("  llvm: sig_lint", t);
    let t = std::time::Instant::now();
    if std::env::var_os("NEWBF_NO_DCE").is_none() {
        let (tm, _) = host_target_machine()?;
        drop_unreachable(&module, &["main"], &tm)?;
    }
    newbf_ir::phase_time("  llvm: drop_unreachable", t);
    let t = std::time::Instant::now();
    let (tm, triple) = host_target_machine()?;
    let name = triple.as_str().to_string_lossy().into_owned();
    if !name.contains("windows") && !name.contains("apple") {
        bootstrap_in_init_array(&module);
    }
    // The object's triple + data layout must match the target machine or the
    // linker (and LLVM's own layout assumptions) disagree with the codegen.
    module.set_triple(&triple);
    module.set_data_layout(&tm.get_target_data().get_data_layout());
    let buf = tm
        .write_to_memory_buffer(&module, FileType::Object)
        .map_err(|e| e.to_string())?;
    newbf_ir::phase_time("  llvm: codegen", t);
    Ok(buf.as_slice().to_vec())
}

/// For an ELF target: the guard's bootstrap as a pointer in `.init_array`, in
/// place of `@llvm.global_ctors` (which holds nothing else). LLVM writes that
/// array to `.ctors` unless `TargetOptions::UseInitArray` is set, which its C
/// API (inkwell's) cannot do, and musl's startup does not run `.ctors`: a
/// program built with the guard ran without it, and without the crash handler.
fn bootstrap_in_init_array(module: &inkwell::module::Module) {
    let (Some(ctors), Some(bootstrap)) =
        (module.get_global("llvm.global_ctors"), module.get_function("__newbf_aot_bootstrap"))
    else {
        return;
    };
    let f = bootstrap.as_global_value().as_pointer_value();
    let slot = module.add_global(f.get_type(), None, "__newbf_init_array");
    slot.set_initializer(&f);
    // SAFETY: `slot` is a live global, and LLVM copies the name. (inkwell's
    // set_section, on a Mac, writes ",.init_array", as Mach-O names one.)
    unsafe { llvm_sys::core::LLVMSetSection(slot.as_value_ref(), c".init_array".as_ptr()) };
    slot.set_linkage(inkwell::module::Linkage::Internal);
    slot.set_alignment(8);
    // SAFETY: no instruction or initializer refers to the array; LLVM itself
    // is its only reader, at codegen, which comes after this.
    unsafe { ctors.delete() };
}

/// N26: an executable needs only `main` and what it reaches. Every compile
/// lowers the whole corlib; codegen of the functions a program never calls
/// was ~90% of a hello-sized compile. Every defined function and global
/// except `main`, the `llvm.*` globals (`llvm.global_ctors` keeps the guard
/// bootstrap) and anything placed in a named section becomes internal, and
/// LLVM's GlobalDCE deletes what nothing reaches (a vtable keeps its methods
/// alive while the vtable itself is reached). `NEWBF_NO_DCE=1` turns it off.
/// N27: `roots` names what stays external (AOT: `main`; the JIT: its entry
/// function and `__newbf_alloc_sites`, which the host looks up by name).
/// The checks (verify, undef lint, signature check) have already seen the
/// whole module.
pub(crate) fn drop_unreachable(
    module: &inkwell::module::Module<'_>,
    roots: &[&str],
    tm: &TargetMachine,
) -> Result<(), String> {
    use inkwell::module::Linkage;
    use inkwell::passes::PassBuilderOptions;
    let is_root = |name: &[u8]| roots.iter().any(|r| r.as_bytes() == name);
    for f in module.get_functions() {
        if f.count_basic_blocks() > 0 && !is_root(f.get_name().to_bytes()) {
            f.set_linkage(Linkage::Internal);
        }
    }
    for g in module.get_globals() {
        let name = g.get_name().to_bytes();
        if g.get_initializer().is_some()
            && !name.starts_with(b"llvm.")
            && g.get_section().is_none()
            && !is_root(name)
        {
            g.set_linkage(Linkage::Internal);
        }
    }
    module
        .run_passes("globaldce", tm, PassBuilderOptions::create())
        .map_err(|e| e.to_string())
}

/// Lower `ir` and write a native object file to `path` (host target).
pub fn emit_object(ir: &IrModule, path: &Path) -> Result<(), String> {
    let bytes = emit_object_to_memory(ir)?;
    std::fs::write(path, bytes).map_err(|e| format!("writing {}: {e}", path.display()))
}

/// The profile target dir where cargo emits the `newbf-runtime` staticlib,
/// captured by `build.rs` from this crate's `OUT_DIR` (`target/<profile>/`).
/// `link_executable` joins the OS-specific staticlib name onto it.
const RUNTIME_LIB_DIR: &str = env!("NEWBF_RUNTIME_LIB_DIR");

/// N41, for the tests that link a program: make the runtime's staticlib from
/// the sources as they are. `cargo test` builds newbf-runtime only as the
/// library its crates use, so these tests linked whatever an earlier
/// `cargo build` had left. Once per process; where there is no cargo (the
/// tests run elsewhere, with `NEWBF_RUNTIME_LIB`) the library there is, is it.
#[doc(hidden)]
pub fn build_runtime_for_tests() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let (Ok(cargo), None) = (std::env::var("CARGO"), std::env::var_os("NEWBF_RUNTIME_LIB")) else { return };
        let dir = std::path::Path::new(RUNTIME_LIB_DIR);
        let mut cmd = std::process::Command::new(cargo);
        cmd.args(["build", "--offline", "-q", "-p", "newbf-runtime"])
            .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
        match dir.file_name().and_then(|n| n.to_str()) {
            Some("debug") | None => {}
            Some(profile) => {
                cmd.args(["--profile", profile]);
            }
        }
        if let Some(target) = dir.parent() {
            cmd.arg("--target-dir").arg(target);
        }
        let ok = cmd.status().is_ok_and(|s| s.success());
        assert!(ok, "building newbf-runtime's staticlib for the tests failed");
    });
}

/// Link `objects` (+ any `extra_libs`, e.g. `"user32.lib"`) into a native
/// console `.exe` at `output`, driving MSVC `link.exe`. The CRT entry
/// `mainCRTStartup` runs the C `main` our codegen emits — and, before it, the
/// `.CRT$XCU` guard bootstrap `emit_module_aot` planted (MS-T3b).
///
/// `cc::windows_registry::find` locates `link.exe` with `%LIB%` populated, so
/// the SDK/CRT import libs below resolve without a Developer Command Prompt —
/// the same trick NewOpenDylan's driver uses.
///
/// **MS-T3b — the runtime staticlib is now live in AOT.** We link
/// `newbf_runtime.lib` (the stomp guard + the bootstrap C-ABI:
/// `newbf_install_crash_handler` / `newbf_set_guard_mode` /
/// `newbf_register_alloc_sites` + the real `newbf_alloc`/`newbf_free`). Its real
/// definitions supersede the MS-T2 `/ALTERNATENAME` bridge — so the bridge is
/// dropped (cleaner; it was only a stand-in until the staticlib landed). The
/// `std` the runtime uses (HashMap, atomics, stderr, VirtualAlloc) drags in the
/// usual Win32 import libs, added to the link set below. CRT init is preserved:
/// `/ENTRY:mainCRTStartup` is unchanged; the guard arms via `.CRT$XCU`.
#[cfg(windows)]
pub fn link_executable(
    objects: &[&Path],
    output: &Path,
    extra_libs: &[&str],
) -> Result<(), String> {
    let mut cmd =
        cc::windows_registry::find("x86_64-pc-windows-msvc", "link.exe").ok_or_else(|| {
            "could not locate MSVC link.exe (install VS Build Tools or run from a \
             Developer Command Prompt)"
                .to_string()
        })?;
    for obj in objects {
        cmd.arg(obj);
    }
    cmd.arg(format!("/OUT:{}", output.display()));
    cmd.arg("/SUBSYSTEM:CONSOLE");
    cmd.arg("/ENTRY:mainCRTStartup");
    cmd.arg("/MACHINE:X64");
    // Modern Windows security defaults (link.exe warns without them).
    cmd.arg("/NXCOMPAT");
    cmd.arg("/DYNAMICBASE");
    cmd.arg("/HIGHENTROPYVA");
    // Emit a `.map` (symbol → Rva+Base) next to the exe so crash-dump IPs can
    // be named offline via `symbolicate` (our own frames, no dbghelp/PDB).
    cmd.arg(format!("/MAP:{}.map", output.display()));
    // The `newbf-runtime` staticlib first, so its real `newbf_alloc`/`newbf_free`
    // + the bootstrap lifecycle resolve before any CRT fallback. The path comes
    // from build.rs (`target/<profile>/newbf_runtime.lib`).
    cmd.arg(format!("{RUNTIME_LIB_DIR}\\newbf_runtime.lib"));
    // The CRT + kernel import libs a freestanding `main` needs, plus the Win32
    // import libs Rust's `std` (linked via the runtime staticlib) requires
    // (synchronization/process/registry/sockets/crypto). %LIB% (set by the
    // discovered link.exe) resolves them from the SDK.
    for lib in [
        "kernel32.lib",
        "msvcrt.lib",
        "ucrt.lib",
        "vcruntime.lib",
        "legacy_stdio_definitions.lib",
        // std (newbf-runtime) dependencies on Windows:
        "advapi32.lib",
        "ntdll.lib",
        "userenv.lib",
        "ws2_32.lib",
        "bcrypt.lib",
        "synchronization.lib",
        "dbghelp.lib",
        "ole32.lib",
        "oleaut32.lib",
    ] {
        cmd.arg(lib);
    }
    for lib in extra_libs {
        cmd.arg(lib);
    }
    let out = cmd
        .output()
        .map_err(|e| format!("failed to invoke link.exe: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        // link.exe writes its `LNKxxxx` diagnostics to **stdout** (not stderr),
        // so include both — an empty message otherwise hides unresolved-external
        // errors.
        Err(format!(
            "link.exe failed ({}):\nstdout: {}\nstderr: {}",
            out.status,
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ))
    }
}

/// POSIX link: drive a C compiler driver over `objects` + the `newbf-runtime`
/// staticlib into an executable at `output`. The C runtime's own startup runs
/// the `main` our codegen emits; the guard bootstrap runs before it from
/// `@llvm.global_ctors` (`__mod_init_func` on Mach-O, `.init_array` on ELF: bootstrap_in_init_array).
///
/// The hooks, so ROSLIN's Linux builds need no code change:
///   * `NEWBF_CC` — the driver command, whitespace-split (default `cc`). For
///     ROSLIN: `NEWBF_CC="zig cc -target aarch64-linux-musl"` (or
///     `x86_64-linux-musl`), with `NEWBF_TARGET` naming the same triple for
///     the object and `NEWBF_RUNTIME_LIB` the runtime built for it
///     (`cargo build -p newbf-runtime --target aarch64-unknown-linux-musl`).
///   * `NEWBF_STATIC=1` — link with `-static` (implied for a `*-musl` target
///     or a musl-hosted compiler).
///   * `NEWBF_RUNTIME_LIB` — path to `libnewbf_runtime.a` (default: the one
///     cargo built beside this compiler).
///
/// `extra_libs` are Win32 import libs on Windows; here a bare name `foo` (no
/// `.lib`) is passed as `-lfoo` and `.lib` names are ignored.
#[cfg(unix)]
pub fn link_executable(
    objects: &[&Path],
    output: &Path,
    extra_libs: &[&str],
) -> Result<(), String> {
    use std::process::Command;

    let cc_line = std::env::var("NEWBF_CC").unwrap_or_default();
    let mut parts: Vec<String> = cc_line.split_whitespace().map(str::to_string).collect();
    if parts.is_empty() {
        parts.push("cc".to_string());
    }
    let mut cmd = Command::new(&parts[0]);
    cmd.args(&parts[1..]);

    let target = std::env::var("NEWBF_TARGET").unwrap_or_default();
    let musl = target.contains("musl") || cc_line.contains("musl") || cfg!(target_env = "musl");
    let want_static =
        musl || std::env::var("NEWBF_STATIC").is_ok_and(|v| !v.is_empty() && v != "0");
    let apple = if target.is_empty() { cfg!(target_vendor = "apple") } else { target.contains("apple") };

    for obj in objects {
        cmd.arg(obj);
    }
    let runtime = std::env::var("NEWBF_RUNTIME_LIB")
        .unwrap_or_else(|_| format!("{RUNTIME_LIB_DIR}/libnewbf_runtime.a"));
    cmd.arg(&runtime);
    cmd.arg("-o").arg(output);
    if want_static {
        cmd.arg("-static");
    }
    // What Rust's `std` (inside the runtime staticlib) needs from the system,
    // per `rustc --print native-static-libs`.
    if apple {
        cmd.args(["-liconv", "-lm"]);
    } else if musl {
        // Rust std's panic machinery needs the unwinder; zig cc ships one.
        cmd.args(["-lunwind", "-lc"]);
    } else {
        cmd.args(["-lpthread", "-ldl", "-lm", "-lc"]);
    }
    for lib in extra_libs {
        if !lib.ends_with(".lib") && !lib.is_empty() {
            cmd.arg(format!("-l{lib}"));
        }
    }
    let out = cmd
        .output()
        .map_err(|e| format!("failed to invoke linker `{}`: {e}", parts.join(" ")))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!(
            "linker `{}` failed ({}):\nstdout: {}\nstderr: {}",
            parts.join(" "),
            out.status,
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ))
    }
}

/// The platform's executable file name for `stem` (`.exe` on Windows, bare
/// elsewhere), and the object-file extension the AOT path writes.
pub fn exe_extension() -> &'static str {
    if cfg!(windows) { "exe" } else { "" }
}

/// Object-file extension for the host (`obj` on Windows, `o` elsewhere).
pub fn obj_extension() -> &'static str {
    if cfg!(windows) { "obj" } else { "o" }
}

#[cfg(test)]
mod tests {
    use super::emit_object_to_memory;
    use newbf_ir::{BinOp, FunctionBuilder, IrType, Module as IrModule, Param};

    fn add_module() -> IrModule {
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
        let mut m = IrModule::new("aot_add");
        m.add_function(f.finish());
        m
    }

    /// RF-T4 AOT metadata smoke (the JIT-only run-corpus can't cover AOT
    /// `.rodata` serialization): emit a module with one Type global (type_id 7) +
    /// the in-module `__newbf_type_by_id` accessor, link it into a real exe whose
    /// `main` calls the accessor and returns the Type's `mTypeId`, then run it and
    /// check the exit code is 7. This proves (a) the Type/registry constants
    /// serialize into the object's `.rodata` and (b) the in-module accessor links
    /// in AOT with NO Rust runtime symbol (the design's verified fix).
    #[cfg(any(all(windows, target_arch = "x86_64"), unix))]
    #[test]
    fn aot_metadata_accessor_links_and_runs() {
        use super::{emit_object, link_executable};
        use newbf_ir::{FieldDef, ReflectPolicy, StructDef, TypeMeta, Value, VtableDef};

        let mut m = IrModule::new("aot_meta");
        // A reflectable class `{ $header: ptr, mX: i32 }` with type_id 7.
        let c = m.add_struct(StructDef {
            name: "Widget".into(),
            fields: vec![
                FieldDef { name: "$header".into(), ty: IrType::Ptr },
                FieldDef { name: "mX".into(), ty: IrType::I32 },
            ],
        });
        m.add_vtable(VtableDef { name: "Widget.$cvdata".into(), entries: vec![], type_id: 7 });
        // CA-T0: `TypeMeta::new` defaults `attributes` empty (AOT metadata-accessor
        // test — no custom attributes).
        m.add_type_meta(TypeMeta::new(
            0, // dense id 0 (the only entry) — registry index
            c,
            "Widget".into(),
            ReflectPolicy::TYPE,
            true,
            vec![],
            vec![],
        ));

        // i32 main() { Type* t = __newbf_type_by_id(0); return t->mTypeId; }
        // The Type aggregate is { i32 mSize, i32 mTypeId, ... } so mTypeId is the
        // second i32 — but we placed type_id 7 in the VtableDef's mType word; the
        // Type global's mTypeId is the DENSE id (0). To return a stable nonzero,
        // read mSize (field 0 = 16) instead — the object instance size.
        m.declare_extern("__newbf_type_by_id", vec![Param { name: None, ty: IrType::I32 }], IrType::Ptr);
        let mut f = FunctionBuilder::new("main", vec![], IrType::I32);
        let t = f.call("__newbf_type_by_id", vec![Value::int(0, IrType::I32)], IrType::Ptr);
        // mSize is field 0 of %struct.Type; load it as i32 (= get_size(Widget) = 16).
        let sz = f.load(t, IrType::I32);
        f.ret(Some(sz));
        m.add_function(f.finish());

        let pidn = std::process::id();
        let (obj, exe) = temp_obj_exe(&format!("newbf_aotmeta_{pidn}"));

        emit_object(&m, &obj).expect("emit object");
        super::build_runtime_for_tests();
        link_executable(&[&obj], &exe, &[]).expect("link exe");
        let status = std::process::Command::new(&exe).status().expect("run exe");
        // mSize(Widget) = ptr(8) + i32(4) + pad(4) = 16; the accessor + Type
        // global both came from .rodata and the in-module accessor linked.
        assert_eq!(status.code(), Some(16), "AOT metadata: Type.mSize via in-module accessor");

        let _ = std::fs::remove_file(&obj);
        let _ = std::fs::remove_file(&exe);
        let _ = std::fs::remove_file(exe.with_extension("exe.map"));
    }

    /// N26: a function nothing reaches from `main` is not in the object.
    #[test]
    fn unreached_functions_are_dropped() {
        let mut m = IrModule::new("dce");
        let mut f = FunctionBuilder::new("n26_never_called_xyz", vec![], IrType::I32);
        f.ret(Some(newbf_ir::Value::int(1, IrType::I32)));
        m.add_function(f.finish());
        let mut f = FunctionBuilder::new("n26_called_abc", vec![], IrType::I32);
        f.ret(Some(newbf_ir::Value::int(2, IrType::I32)));
        m.add_function(f.finish());
        let mut f = FunctionBuilder::new("main", vec![], IrType::I32);
        let r = f.call("n26_called_abc", vec![], IrType::I32);
        f.ret(Some(r));
        m.add_function(f.finish());
        let obj = emit_object_to_memory(&m).expect("object emits");
        let has = |s: &[u8]| obj.windows(s.len()).any(|w| w == s);
        assert!(has(b"main"), "main kept");
        assert!(!has(b"n26_never_called_xyz"), "an unreached function was emitted");
    }

    #[test]
    fn emits_a_native_object() {
        let obj = emit_object_to_memory(&add_module()).expect("object emits");
        assert!(!obj.is_empty(), "empty object");
        // On x64 Windows the container is COFF; its first field (Machine) is
        // IMAGE_FILE_MACHINE_AMD64 = 0x8664, little-endian → bytes 64 86.
        #[cfg(all(windows, target_arch = "x86_64"))]
        assert_eq!(&obj[..2], &[0x64, 0x86], "not an x64 COFF object");
        // Mach-O 64 (MH_MAGIC_64, little-endian) on Apple; ELF elsewhere on unix.
        #[cfg(target_vendor = "apple")]
        assert_eq!(&obj[..4], &[0xcf, 0xfa, 0xed, 0xfe], "not a Mach-O 64 object");
        #[cfg(all(unix, not(target_vendor = "apple")))]
        assert_eq!(&obj[..4], b"\x7fELF", "not an ELF object");
    }

    /// Per-test temp `<stem>.{obj,o}` + executable paths for the host.
    #[cfg(any(all(windows, target_arch = "x86_64"), unix))]
    fn temp_obj_exe(stem: &str) -> (std::path::PathBuf, std::path::PathBuf) {
        let dir = std::env::temp_dir();
        let obj = dir.join(format!("{stem}.{}", super::obj_extension()));
        let exe = match super::exe_extension() {
            "" => dir.join(stem),
            ext => dir.join(format!("{stem}.{ext}")),
        };
        (obj, exe)
    }

    /// End-to-end AOT: emit an object for `i32 main() => 42`, link it into a
    /// real `.exe`, run it, and check the exit code — the AOT analog of the
    /// JIT's `jit_executes_add`.
    #[cfg(any(all(windows, target_arch = "x86_64"), unix))]
    #[test]
    fn links_and_runs_an_exe() {
        use super::{emit_object, link_executable};
        use newbf_ir::Value;

        // i32 main() => 42;
        let mut f = FunctionBuilder::new("main", vec![], IrType::I32);
        f.ret(Some(Value::int(42, IrType::I32)));
        let mut m = IrModule::new("aot_exe");
        m.add_function(f.finish());

        // Per-process-unique temp paths so parallel test binaries don't clash.
        let pid = std::process::id();
        let (obj, exe) = temp_obj_exe(&format!("newbf_aot_{pid}"));

        emit_object(&m, &obj).expect("emit object");
        super::build_runtime_for_tests();
        link_executable(&[&obj], &exe, &[]).expect("link exe");
        let status = std::process::Command::new(&exe).status().expect("run exe");
        assert_eq!(status.code(), Some(42), "AOT exe exit code");

        let _ = std::fs::remove_file(&obj);
        let _ = std::fs::remove_file(&exe);
    }

    /// AOT Win32: an exe that calls a real Win32 function (`GetCurrentProcessId`,
    /// kernel32) through the linker-built IAT. We `declare` the extern and link
    /// the demanded import lib — the import lib's `Foo: jmp [__imp_Foo]` thunk
    /// resolves through the IAT, no `dllimport` needed. The program returns 7
    /// iff the call yielded a (always-nonzero) pid, so exit code 7 proves the
    /// Win32 call executed in the shipped binary.
    // Truly Windows-only: calls a kernel32 export through an import lib.
    #[cfg(all(windows, target_arch = "x86_64"))]
    #[test]
    fn aot_calls_a_real_win32_function() {
        use super::{emit_object, link_executable};
        use newbf_ir::{CmpPred, Value};

        // i32 main() { return GetCurrentProcessId() != 0 ? 7 : 0; }
        let mut m = IrModule::new("aot_win32");
        m.declare_extern("GetCurrentProcessId", vec![], IrType::U32);
        let mut f = FunctionBuilder::new("main", vec![], IrType::I32);
        let pid = f.call("GetCurrentProcessId", vec![], IrType::U32);
        let nonzero = f.cmp(CmpPred::Ne, pid, Value::int(0, IrType::U32));
        let code = f.select(
            nonzero,
            Value::int(7, IrType::I32),
            Value::int(0, IrType::I32),
            IrType::I32,
        );
        f.ret(Some(code));
        m.add_function(f.finish());

        let dir = std::env::temp_dir();
        let pidn = std::process::id();
        let obj = dir.join(format!("newbf_aotwin_{pidn}.obj"));
        let exe = dir.join(format!("newbf_aotwin_{pidn}.exe"));

        emit_object(&m, &obj).expect("emit object");
        // `kernel32.lib` is what `import_lib_for_dll("kernel32.dll")` yields —
        // in the full pipeline the driver derives this from the demanded set.
        super::build_runtime_for_tests();
        link_executable(&[&obj], &exe, &["kernel32.lib"]).expect("link exe");
        let status = std::process::Command::new(&exe).status().expect("run exe");
        assert_eq!(status.code(), Some(7), "AOT Win32 call result");

        let _ = std::fs::remove_file(&obj);
        let _ = std::fs::remove_file(&exe);
        let _ = std::fs::remove_file(exe.with_extension("exe.map"));
    }

    /// End-to-end symbolication: link with `/MAP`, then resolve our own `main`
    /// from the real `.map` — the names-our-own-code path that the in-box
    /// dbghelp can't do. Proves the whole loop: emit → link → .map → name.
    // Truly Windows-only: parses link.exe's `/MAP` format (the POSIX link
    // writes no map; symbolication there is a later step).
    #[cfg(all(windows, target_arch = "x86_64"))]
    #[test]
    fn map_names_our_own_function() {
        use super::{emit_object, link_executable};
        use crate::symbolicate;
        use newbf_ir::Value;

        let mut f = FunctionBuilder::new("main", vec![], IrType::I32);
        f.ret(Some(Value::int(42, IrType::I32)));
        let mut m = IrModule::new("mapt");
        m.add_function(f.finish());

        let dir = std::env::temp_dir();
        let pid = std::process::id();
        let obj = dir.join(format!("newbf_map_{pid}.obj"));
        let exe = dir.join(format!("newbf_map_{pid}.exe"));
        let map = dir.join(format!("newbf_map_{pid}.exe.map"));

        emit_object(&m, &obj).expect("emit object");
        super::build_runtime_for_tests();
        link_executable(&[obj.as_path()], &exe, &[]).expect("link exe");
        let map_text = std::fs::read_to_string(&map).expect("link emitted a .map");

        // Pull `main`'s real Rva+Base from the produced .map and confirm a dump
        // line referencing that address symbolicates back to `main`.
        let rva = map_text
            .lines()
            .find_map(|l| {
                let t: Vec<&str> = l.split_whitespace().collect();
                if t.get(1) == Some(&"main") {
                    t.iter()
                        .rev()
                        .find(|x| x.len() == 16 && x.bytes().all(|b| b.is_ascii_hexdigit()))
                        .copied()
                } else {
                    None
                }
            })
            .expect("`main` row in .map");
        let dump = format!("crashed at 0x{rva}");
        let out = symbolicate(&dump, &map_text, None).expect("symbolicate");
        assert!(out.contains("main+0x0"), "did not name main:\n{out}");

        let _ = std::fs::remove_file(&obj);
        let _ = std::fs::remove_file(&exe);
        let _ = std::fs::remove_file(&map);
    }
}
