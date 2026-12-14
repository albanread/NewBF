//! `newbf-driver` — the NewBF command-line driver.
//!
//! Orchestrates the compiler pipeline and exposes a `dump-<phase>`
//! subcommand for every phase, per the phase-report convention
//! (MANIFESTO core decision 12). At Sprint 01 only `--version` is live;
//! the phase subcommands are stubs that land sprint by sprint.

use clap::{Parser, Subcommand};
use newbf_parser::names::{Build, host, set_build};

/// Version banner. The LLVM backend is pinned but inactive until the
/// LLVM sprint, so the banner advertises it as `pending`.
const VERSION_BANNER: &str = concat!(env!("CARGO_PKG_VERSION"), " (LLVM 22.1, pending)");

/// What is made (N49): for the names that `#if` knows.
#[derive(clap::Args)]
struct Made {
    /// A name that `#if` is to know in every file, or with `!` before it one
    /// that no project's settings are to define. May be given again.
    #[arg(short = 'D', value_name = "NAME", global = true, value_parser = name_of)]
    define: Vec<String>,
    /// The configuration of the projects: `Debug`, `Release`, `Test`, or one of
    /// their own.
    #[arg(long, value_name = "NAME", global = true, default_value = "Debug")]
    config: String,
    /// The same as `--config Release`.
    #[arg(long, global = true)]
    release: bool,
}

impl Made {
    fn build(&self, target: Option<String>) -> Build {
        let usual = Build::default();
        let config = if self.release { "Release" } else { &self.config };
        Build { target: target.unwrap_or(usual.target), config: config.to_string(), defines: self.define.clone() }
    }

    /// What says the same to another driver.
    fn args(&self) -> Vec<String> {
        let mut all = vec!["--config".to_string(), self.build(None).config];
        all.extend(self.define.iter().map(|d| format!("-D{d}")));
        all
    }

    /// Whether this driver has a program check itself: a debug driver does, as
    /// upstream's debug build.
    fn checks(&self) -> bool {
        cfg!(debug_assertions) && !self.build(None).config.contains("Release")
    }
}

fn name_of(text: &str) -> Result<String, String> {
    let name = text.strip_prefix('!').unwrap_or(text);
    let word = name.chars().all(|c| c.is_alphanumeric() || c == '_') && name.chars().next().is_some_and(|c| !c.is_numeric());
    if word { Ok(text.to_string()) } else { Err("a name is letters, digits and `_`; it has no value".into()) }
}

#[derive(Parser)]
#[command(
    name = "newbf-driver",
    version = VERSION_BANNER,
    about = "NewBF — a Rust + LLVM compiler for the Beef language",
    long_about = None
)]
struct Cli {
    #[command(flatten)]
    made: Made,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Compile a .bf file or directory to a native `.exe` (AOT): parse →
    /// analyze → lower → emit object → link. Win32 imports the program calls
    /// are discovered via sema and their import libs linked automatically.
    Compile {
        /// Path to a `.bf` source file or a directory.
        input: String,
        /// Output `.exe` path (default: the input with a `.exe` extension).
        #[arg(short, long)]
        output: Option<String>,
    },
    /// JIT-compile a .bf file or directory and run its `Program.Main` in
    /// this process (no object, no link). The process exits with Main's
    /// `int32` result. Only Main and what it reaches is compiled (N27;
    /// `NEWBF_NO_DCE=1` compiles everything).
    Run {
        /// Path to a `.bf` source file or a directory.
        input: String,
        /// The program's arguments, for a `Main(String[] args)`.
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Tell the mistakes of a .bf file or directory, each as
    /// `file:line:column: error: …`, and make nothing of it (N47). A program
    /// that is half-written is checked as far as it can be read. Exits with 1
    /// where there is an error.
    Check {
        /// Path to a `.bf` source file or a directory.
        input: String,
        /// In this process: what `check` starts for itself.
        #[arg(long, hide = true)]
        here: bool,
    },
    /// Serve an editor that speaks the Language Server Protocol, on the standard
    /// input and output (N48; `docs/GUIDE.md` has what it can and needs).
    Lsp,
    /// Start the REPL (the JIT). Lands in phase 3.
    Repl,
    /// Dump the token stream for a .bf file (the lexer phase report).
    DumpTokens {
        /// Path to a `.bf` source file.
        input: String,
    },
    /// Dump the parsed AST of a .bf statement fragment (the parser phase
    /// report). Whole-file parsing (with declarations) lands in Sprint 04.
    DumpParse {
        /// Path to a `.bf` source file (a statement fragment).
        input: String,
    },
    /// Dump the parsed AST of a whole .bf file (the declaration-parser
    /// phase report — using directives, namespaces, types, members).
    DumpAst {
        /// Path to a `.bf` source file.
        input: String,
    },
    /// Dump the definition graph for a .bf file or a directory of them (the
    /// sema phase report — namespaces, types with full shapes, members,
    /// usings). A directory is walked recursively and analyzed as one
    /// program (open namespaces merge across files).
    DumpDefs {
        /// Path to a `.bf` source file or a directory.
        input: String,
    },
    /// Dump the typed SSA IR for a .bf file or directory (the IR phase
    /// report). Sprint 06b lowers the primitive kernel; richer constructs
    /// are skipped without panicking.
    DumpIr {
        /// Path to a `.bf` source file or a directory.
        input: String,
    },
    /// Dump the LLVM IR for a .bf file or directory (the backend phase
    /// report). Lowers the typed SSA IR to LLVM via inkwell; the same
    /// module feeds the ORC JIT and AOT object emission.
    DumpLlvm {
        /// Path to a `.bf` source file or a directory.
        input: String,
    },
    /// Symbolicate a crash dump's raw hex IPs against a linker `.map` —
    /// frames-with-names for our own code, no dbghelp/PDB needed.
    Symbolicate {
        /// `.map` emitted by the linker; `compile` produces `<exe>.map`.
        #[arg(short, long)]
        map: String,
        /// Crash-dump file to rewrite (default: stdin).
        input: Option<String>,
        /// Write the rewritten dump here (default: stdout).
        #[arg(short, long)]
        output: Option<String>,
        /// Runtime exe base in hex for the ASLR slide (default: the `.map`'s
        /// preferred base).
        #[arg(long)]
        runtime_base: Option<String>,
    },
}

fn main() {
    // Arm the compiler process first thing: a fault (ours, or a JIT'd /
    // comptime fault running in-process) prints a signal-safe crash dump
    // instead of dying silently (MANIFESTO core decision 16).
    newbf_runtime::install_crash_handler();

    // MS-T3: enable the debug memory guard for the AOT-less JIT/`run` paths.
    // The MODE atomic lives in *this* host process's `newbf-runtime`; JIT'd
    // Beef code's `newbf_alloc`/`newbf_free` (resolved via the MS-T0 absolute-
    // symbol seam) then route through the quarantining stomp allocator so a
    // UAF faults and a double-free aborts (memory-safety.md §A5). Stomp on a
    // debug driver, Thunk passthrough in release (the strip is by the host's
    // own profile here, distinct from AOT's per-target-program profile — A5).
    #[cfg(debug_assertions)]
    newbf_runtime::set_guard_mode(newbf_runtime::GuardMode::Stomp);

    let cli = Cli::parse();
    // (What `run` makes is for here, whatever an object would be for.)
    let here = matches!(cli.command, Some(Command::Run { .. })).then(host);
    set_build(cli.made.build(here));
    match cli.command {
        None => {
            // Bare invocation prints the same banner as `--version`, so
            // the Sprint 01 demo works either way.
            println!("newbf-driver {VERSION_BANNER}");
        }
        Some(Command::Compile { input, output }) => {
            newbf_sema::set_bounds_checks(false);
            compile(&input, output.as_deref())
        }
        Some(Command::Run { input, args }) => {
            newbf_runtime::set_program_args(args);
            // N38: the debug driver's `run` also checks indices, as
            // upstream's debug build does. `NEWBF_CHECKS=1` (or 0) decides
            // for `run` and `compile`, whatever the driver.
            newbf_sema::set_bounds_checks(cli.made.checks());
            run(&input)
        }
        Some(Command::Check { input, here }) => {
            newbf_sema::set_bounds_checks(cli.made.checks());
            check(&input, here, &cli.made)
        }
        Some(Command::Lsp) => {
            newbf_sema::set_bounds_checks(cli.made.checks());
            std::process::exit(newbf_lsp::serve())
        }
        Some(Command::Repl) => {
            eprintln!("repl: not yet implemented (SPRINTS.md phase 3)");
        }
        Some(Command::DumpTokens { input }) => match std::fs::read_to_string(&input) {
            Ok(src) => {
                let tokens = newbf_lexer::lex(&src, newbf_lexer::FileId(0));
                print!("{}", newbf_lexer::format_tokens(&src, &tokens));
            }
            Err(e) => {
                eprintln!("dump-tokens: cannot read {input}: {e}");
                std::process::exit(1);
            }
        },
        Some(Command::DumpParse { input }) => match std::fs::read_to_string(&input) {
            Ok(src) => {
                let (stmts, diags) = newbf_parser::parse_fragment(&src, newbf_lexer::FileId(0));
                print!("{}", newbf_parser::format_parse(&src, &stmts));
                for d in &diags {
                    eprintln!("{}..{}: {}", d.span.lo, d.span.hi, d.message);
                }
                if !diags.is_empty() {
                    std::process::exit(1);
                }
            }
            Err(e) => {
                eprintln!("dump-parse: cannot read {input}: {e}");
                std::process::exit(1);
            }
        },
        Some(Command::DumpAst { input }) => match std::fs::read_to_string(&input) {
            Ok(src) => {
                let (unit, diags) = newbf_parser::parse_file(&src, newbf_lexer::FileId(0));
                print!("{}", newbf_parser::format_ast(&src, &unit));
                for d in &diags {
                    eprintln!("{}..{}: {}", d.span.lo, d.span.hi, d.message);
                }
                if !diags.is_empty() {
                    std::process::exit(1);
                }
            }
            Err(e) => {
                eprintln!("dump-ast: cannot read {input}: {e}");
                std::process::exit(1);
            }
        },
        Some(Command::DumpDefs { input }) => dump_defs(&input),
        Some(Command::DumpIr { input }) => dump_ir(&input),
        Some(Command::DumpLlvm { input }) => dump_llvm(&input),
        Some(Command::Symbolicate {
            map,
            input,
            output,
            runtime_base,
        }) => symbolicate_cmd(
            &map,
            input.as_deref(),
            output.as_deref(),
            runtime_base.as_deref(),
        ),
    }
}

/// The `.bf` files of a program: `input` if it is a file; those of a folder's
/// project and of what it depends on, each in a project of its own, where it has
/// a `BeefProj.toml` (or a `BeefSpace.toml`); else every one under it.
fn sources(input: &str, who: &str) -> Vec<std::path::PathBuf> {
    let root = std::path::Path::new(input);
    let mut paths = Vec::new();
    if root.is_file() {
        paths.push(root.to_path_buf());
    } else {
        match newbf_sema::Workspace::of(root) {
            Ok(Some(w)) => {
                w.set();
                paths = w.files;
                if paths.is_empty() {
                    eprintln!("{who}: the project at {input} has no Beef in it (no `src`, or it is a `CustomBuild`)");
                    std::process::exit(1);
                }
            }
            Ok(None) => newbf_sema::bf_files(root, &mut paths),
            Err(e) => {
                eprintln!("{who}: {e}");
                std::process::exit(1);
            }
        }
    }
    if paths.is_empty() {
        eprintln!("{who}: no .bf files at {input}");
        std::process::exit(1);
    }
    paths
}

fn dump_defs(input: &str) {
    let paths = sources(input, "dump-defs");

    // Read + parse every file; keep sources and units alive for the borrow.
    let mut srcs: Vec<String> = Vec::with_capacity(paths.len());
    for path in &paths {
        match std::fs::read_to_string(path) {
            Ok(s) => srcs.push(s),
            Err(e) => {
                eprintln!("dump-defs: cannot read {}: {e}", path.display());
                std::process::exit(1);
            }
        }
    }
    let mut units = Vec::with_capacity(paths.len());
    let mut parse_diags = 0usize;
    for (i, src) in srcs.iter().enumerate() {
        let (unit, diags) = newbf_parser::parse_file(src, newbf_lexer::FileId(i as u32));
        parse_diags += diags.len();
        units.push(unit);
    }
    let files: Vec<newbf_sema::SourceFile<'_>> = srcs
        .iter()
        .zip(units.iter())
        .enumerate()
        .map(|(i, (src, unit))| newbf_sema::SourceFile {
            file: newbf_lexer::FileId(i as u32),
            src,
            unit,
            name: paths[i].to_str().unwrap_or(""),
        })
        .collect();

    let program = newbf_sema::analyze(&files);
    print!("{}", newbf_sema::format_defs(&program));

    if parse_diags > 0 {
        eprintln!(
            "(note: {parse_diags} parse diagnostics across {} files)",
            paths.len()
        );
    }
    for d in &program.diagnostics {
        eprintln!("{}..{}: {}", d.span.lo, d.span.hi, d.message);
    }
    if !program.diagnostics.is_empty() {
        std::process::exit(1);
    }
}

/// What a check that came to its end says before the mistakes: above it is
/// what the program's own methods wrote.
const CHECKED: &str = "\u{1}checked\n";

/// How long a `[Comptime]` method may run in a check.
const COMPTIME_LIMIT: std::time::Duration = std::time::Duration::from_secs(10);

fn check(input: &str, here: bool, made: &Made) {
    let mut files = Vec::new();
    for path in sources(input, "check") {
        match std::fs::read_to_string(&path) {
            Ok(s) => files.push((path.display().to_string(), s)),
            Err(e) => {
                eprintln!("check: cannot read {}: {e}", path.display());
                std::process::exit(1);
            }
        }
    }
    // (The program's `[Comptime]` methods run in the process that checks it:
    // one that faults, or has no end, ends that one and not this.)
    if !here && let Ok(exe) = std::env::current_exe() {
        let told = std::process::Command::new(exe).args(made.args()).args(["check", "--here", "--", input]).output();
        if let Ok(o) = told {
            let text = String::from_utf8_lossy(&o.stdout);
            if let Some(i) = text.rfind(CHECKED) {
                print!("{}", &text[i + CHECKED.len()..]);
                std::process::exit(o.status.code().unwrap_or(1));
            }
            println!("{}", newbf_comptime::ended(&files, &String::from_utf8_lossy(&o.stderr)));
            std::process::exit(1);
        }
    }
    newbf_runtime::limit_comptime(COMPTIME_LIMIT);
    let all = newbf_comptime::check(&files);
    if here {
        print!("{CHECKED}");
    }
    for m in &all {
        println!("{m}");
    }
    if all.iter().any(|m| !m.warning) {
        std::process::exit(1);
    }
}

fn dump_ir(input: &str) {
    let paths = sources(input, "dump-ir");

    let mut srcs: Vec<String> = Vec::with_capacity(paths.len());
    for path in &paths {
        match std::fs::read_to_string(path) {
            Ok(s) => srcs.push(s),
            Err(e) => {
                eprintln!("dump-ir: cannot read {}: {e}", path.display());
                std::process::exit(1);
            }
        }
    }
    let mut units = Vec::with_capacity(paths.len());
    let mut parse_diags = 0usize;
    for (i, src) in srcs.iter().enumerate() {
        let (unit, diags) = newbf_parser::parse_file(src, newbf_lexer::FileId(i as u32));
        parse_diags += diags.len();
        units.push(unit);
    }
    let files: Vec<newbf_sema::SourceFile<'_>> = srcs
        .iter()
        .zip(units.iter())
        .enumerate()
        .map(|(i, (src, unit))| newbf_sema::SourceFile {
            file: newbf_lexer::FileId(i as u32),
            src,
            unit,
            name: paths[i].to_str().unwrap_or(""),
        })
        .collect();

    // Drive comptime member emission to a fixpoint (CB-T4). `run_emission`
    // analyzes + lowers internally each round, splices emitted `extension`s, and
    // strips the emitter/shim before returning (a no-op fast path when the
    // program records no emit generators). Runs before value folding: emission
    // changes the program's *shape*, folding its values.
    let (mut module, emit) = match newbf_comptime::run_emission(&files) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("dump-ir: comptime emission failed: {e}");
            std::process::exit(1);
        }
    };
    // Merge emission diagnostics (a divergent/erroring emitter — the round/byte
    // caps or a generated-code analyze diagnostic) into the diagnostic stream,
    // surfaced like parse/sema diagnostics: report and fail rather than codegen a
    // module from a non-converged or malformed emission (CB-T5).
    if !emit.diagnostics.is_empty() {
        for d in &emit.diagnostics {
            eprintln!("dump-ir: {d}");
        }
        std::process::exit(1);
    }
    // Fold comptime call sites so the IR report reflects the real compiled
    // output (a no-op for programs without `[Comptime]`).
    if let Err(e) = newbf_comptime::fold_comptime(&mut module) {
        eprintln!("dump-ir: comptime evaluation failed: {e}");
        std::process::exit(1);
    }
    print!("{}", newbf_ir::format_ir(&module));

    if parse_diags > 0 {
        eprintln!(
            "(note: {parse_diags} parse diagnostics across {} files)",
            paths.len()
        );
    }
}

fn dump_llvm(input: &str) {
    let paths = sources(input, "dump-llvm");

    let mut srcs: Vec<String> = Vec::with_capacity(paths.len());
    for path in &paths {
        match std::fs::read_to_string(path) {
            Ok(s) => srcs.push(s),
            Err(e) => {
                eprintln!("dump-llvm: cannot read {}: {e}", path.display());
                std::process::exit(1);
            }
        }
    }
    let mut units = Vec::with_capacity(paths.len());
    let mut parse_diags = 0usize;
    for (i, src) in srcs.iter().enumerate() {
        let (unit, diags) = newbf_parser::parse_file(src, newbf_lexer::FileId(i as u32));
        parse_diags += diags.len();
        units.push(unit);
    }
    let files: Vec<newbf_sema::SourceFile<'_>> = srcs
        .iter()
        .zip(units.iter())
        .enumerate()
        .map(|(i, (src, unit))| newbf_sema::SourceFile {
            file: newbf_lexer::FileId(i as u32),
            src,
            unit,
            name: paths[i].to_str().unwrap_or(""),
        })
        .collect();

    // Drive comptime member emission to a fixpoint (CB-T4): analyze + lower +
    // splice emitted `extension`s + strip the emitter/shim, internally (a no-op
    // fast path when no emit generators are recorded). Runs before value folding.
    let (mut module, emit) = match newbf_comptime::run_emission(&files) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("dump-llvm: comptime emission failed: {e}");
            std::process::exit(1);
        }
    };
    // Merge emission diagnostics into the diagnostic stream (CB-T5): a tripped
    // round/byte cap or a generated-code analyze diagnostic is reported and fails
    // the build rather than being silently codegen'd.
    if !emit.diagnostics.is_empty() {
        for d in &emit.diagnostics {
            eprintln!("dump-llvm: {d}");
        }
        std::process::exit(1);
    }
    // Fold comptime call sites so the LLVM report reflects the real compiled
    // output (a no-op for programs without `[Comptime]`).
    if let Err(e) = newbf_comptime::fold_comptime(&mut module) {
        eprintln!("dump-llvm: comptime evaluation failed: {e}");
        std::process::exit(1);
    }
    print!("{}", newbf_llvm::lower_to_string(&module));

    if parse_diags > 0 {
        eprintln!(
            "(note: {parse_diags} parse diagnostics across {} files)",
            paths.len()
        );
    }
}

fn compile(input: &str, output: Option<&str>) {
    let paths = sources(input, "compile");

    let t_all = std::time::Instant::now();
    let mut srcs: Vec<String> = Vec::with_capacity(paths.len());
    for path in &paths {
        match std::fs::read_to_string(path) {
            Ok(s) => srcs.push(s),
            Err(e) => {
                eprintln!("compile: cannot read {}: {e}", path.display());
                std::process::exit(1);
            }
        }
    }
    let mut units = Vec::with_capacity(paths.len());
    let mut parse_diags = 0usize;
    for (i, src) in srcs.iter().enumerate() {
        let (unit, diags) = newbf_parser::parse_file(src, newbf_lexer::FileId(i as u32));
        // N8: a parse error fails the compile, each reported at file:line:col
        // — a recovered parse may have dropped members, and a binary built
        // from it would silently lack them.
        for d in &diags {
            let (line, col) = line_col(src, d.span.lo as usize);
            eprintln!("{}:{line}:{col}: error: {}", paths[i].display(), d.message);
        }
        parse_diags += diags.len();
        units.push(unit);
    }
    if parse_diags > 0 {
        eprintln!("compile: {parse_diags} parse error(s); no output written");
        std::process::exit(1);
    }
    let files: Vec<newbf_sema::SourceFile<'_>> = srcs
        .iter()
        .zip(units.iter())
        .enumerate()
        .map(|(i, (src, unit))| newbf_sema::SourceFile {
            file: newbf_lexer::FileId(i as u32),
            src,
            unit,
            name: paths[i].to_str().unwrap_or(""),
        })
        .collect();

    // `analyze` here feeds Win32 import discovery below (which keys off the
    // user's source, unaffected by emission). Emission re-analyzes + re-lowers
    // internally.
    newbf_ir::phase_time("read+parse user", t_all);
    let t = std::time::Instant::now();
    let program = newbf_sema::analyze(&files);
    newbf_ir::phase_time("analyze (driver)", t);
    let t = std::time::Instant::now();

    // Drive comptime member emission to a fixpoint before codegen (CB-T4):
    // analyze + lower + splice emitted `extension`s + strip the emitter/shim,
    // internally (a no-op fast path when no emit generators are recorded).
    // Emission changes the program's *shape* (new members); it must run before
    // value folding, which collapses values.
    let (mut module, emit) = match newbf_comptime::run_emission(&files) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("compile: comptime emission failed: {e}");
            std::process::exit(1);
        }
    };
    // Merge emission diagnostics into the diagnostic stream (CB-T5): a tripped
    // round/byte cap or a generated-code analyze diagnostic is reported and fails
    // the compile rather than producing a binary from a non-converged or
    // malformed emission.
    for w in newbf_sema::take_warnings() {
        eprintln!("compile: {w}");
    }
    if !emit.diagnostics.is_empty() {
        for d in &emit.diagnostics {
            eprintln!("compile: {d}");
        }
        std::process::exit(1);
    }

    newbf_ir::phase_time("emission (analyze+lower)", t);
    let t = std::time::Instant::now();
    // Evaluate `[Comptime]` functions and fold their call sites into literals
    // (then drop them) before codegen — they are compile-time-only.
    if let Err(e) = newbf_comptime::fold_comptime(&mut module) {
        eprintln!("compile: comptime evaluation failed: {e}");
        std::process::exit(1);
    }

    newbf_ir::phase_time("fold_comptime", t);
    let t = std::time::Instant::now();
    // Discover the Win32 APIs the program imports, resolve them against the
    // oracle, and collect the import libs the linker needs for the IAT.
    let imports = newbf_sema::discover_extern_methods(&program);
    let resolved = newbf_sema::resolve_apis(imports, |name| {
        newbf_winapi::find_function_any_dll(name).map(|f| (f.dll.clone(), f.params.len()))
    });
    let mut import_libs: Vec<String> = resolved
        .iter()
        .filter_map(|r| r.dll.as_deref().and_then(newbf_winapi::import_lib_for_dll))
        .collect();
    import_libs.sort();
    import_libs.dedup();
    // Win32 import libs only mean something to link.exe; a POSIX link resolves
    // `[LinkName]` externs from libc / the runtime staticlib instead.
    if !cfg!(windows) {
        import_libs.clear();
    }

    // Emit the C `main` entry stub forwarding to the Beef entry point.
    add_main_stub(&mut module);

    let exe = match output {
        Some(o) => std::path::PathBuf::from(o),
        None => std::path::Path::new(input).with_extension(newbf_llvm::exe_extension()),
    };
    // `prog` → `prog.o`; `prog.exe` → `prog.obj` (never clobbers the exe).
    let obj = std::path::PathBuf::from(format!(
        "{}.{}",
        exe.with_extension("").display(),
        newbf_llvm::obj_extension()
    ));

    newbf_ir::phase_time("imports+stub", t);
    let t = std::time::Instant::now();
    if let Err(e) = newbf_llvm::emit_object(&module, &obj) {
        eprintln!("compile: emitting object failed: {e}");
        std::process::exit(1);
    }
    newbf_ir::phase_time("emit_object", t);
    let t = std::time::Instant::now();
    let lib_refs: Vec<&str> = import_libs.iter().map(String::as_str).collect();
    if let Err(e) = newbf_llvm::link_executable(&[obj.as_path()], &exe, &lib_refs) {
        eprintln!("compile: link failed: {e}");
        std::process::exit(1);
    }
    let _ = std::fs::remove_file(&obj);
    newbf_ir::phase_time("link", t);
    newbf_ir::phase_time("total", t_all);

    if !import_libs.is_empty() {
        eprintln!(
            "(linked {} Win32 import lib(s): {})",
            import_libs.len(),
            import_libs.join(", ")
        );
    }
    println!("compiled: {}", exe.display());
}

/// `newbf-driver run`: the compile front end (parse errors fatal, comptime
/// emission + folding), then the JIT rooted at the entry, then Main.
fn run(input: &str) {
    let paths = sources(input, "run");
    let t_all = std::time::Instant::now();
    let mut srcs: Vec<String> = Vec::with_capacity(paths.len());
    for path in &paths {
        match std::fs::read_to_string(path) {
            Ok(s) => srcs.push(s),
            Err(e) => {
                eprintln!("run: cannot read {}: {e}", path.display());
                std::process::exit(1);
            }
        }
    }
    let mut units = Vec::with_capacity(paths.len());
    let mut parse_diags = 0usize;
    for (i, src) in srcs.iter().enumerate() {
        let (unit, diags) = newbf_parser::parse_file(src, newbf_lexer::FileId(i as u32));
        for d in &diags {
            let (line, col) = line_col(src, d.span.lo as usize);
            eprintln!("{}:{line}:{col}: error: {}", paths[i].display(), d.message);
        }
        parse_diags += diags.len();
        units.push(unit);
    }
    if parse_diags > 0 {
        eprintln!("run: {parse_diags} parse error(s)");
        std::process::exit(1);
    }
    let files: Vec<newbf_sema::SourceFile<'_>> = srcs
        .iter()
        .zip(units.iter())
        .enumerate()
        .map(|(i, (src, unit))| newbf_sema::SourceFile {
            file: newbf_lexer::FileId(i as u32),
            src,
            unit,
            name: paths[i].to_str().unwrap_or(""),
        })
        .collect();
    let (mut module, emit) = match newbf_comptime::run_emission(&files) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("run: comptime emission failed: {e}");
            std::process::exit(1);
        }
    };
    for w in newbf_sema::take_warnings() {
        eprintln!("run: {w}");
    }
    if !emit.diagnostics.is_empty() {
        for d in &emit.diagnostics {
            eprintln!("run: {d}");
        }
        std::process::exit(1);
    }
    if let Err(e) = newbf_comptime::fold_comptime(&mut module) {
        eprintln!("run: comptime evaluation failed: {e}");
        std::process::exit(1);
    }
    newbf_ir::phase_time("front end", t_all);
    let Some(entry) = program_entry(&mut module) else {
        eprintln!("run: no Main in {input}");
        std::process::exit(1);
    };
    let t = std::time::Instant::now();
    let jit = match newbf_llvm::OrcJit::from_ir_entry(&module, &[entry.0.as_str()]) {
        Ok(j) => j,
        Err(e) => {
            eprintln!("run: {e}");
            std::process::exit(1);
        }
    };
    newbf_ir::phase_time("  jit: build", t);
    let t2 = std::time::Instant::now();
    newbf_llvm::register_alloc_sites_from_jit(&jit, &module);
    let Some(addr) = jit.lookup(&entry.0) else {
        eprintln!("run: {} did not resolve", entry.0);
        std::process::exit(1);
    };
    newbf_ir::phase_time("  jit: materialize (lookup)", t2);
    newbf_ir::phase_time("jit", t);
    let t = std::time::Instant::now();
    // SAFETY: the entry is a nullary `static Main()`; an `int32` result is the
    // exit code, any other return type is called as `void` and exits 0.
    let code = unsafe {
        if entry.1 == newbf_ir::IrType::I32 {
            let main: extern "C" fn() -> i32 = std::mem::transmute(addr);
            main()
        } else {
            let main: extern "C" fn() = std::mem::transmute(addr);
            main();
            0
        }
    };
    newbf_ir::phase_time("run Main", t);
    newbf_ir::phase_time("total", t_all);
    use std::io::Write;
    let _ = std::io::stdout().flush();
    if code != 0 && code & 0xff == 0 && cfg!(unix) {
        eprintln!("run: Main returned {code}, which the shell sees as 0");
    }
    std::process::exit(code);
}

/// The function to start the program at, and what it returns. N38: a Main that
/// takes the arguments, or whose result is not an `int32`, gets a nullary one
/// before it.
fn program_entry(module: &mut newbf_ir::Module) -> Option<(String, newbf_ir::IrType)> {
    use newbf_ir::{FunctionBuilder, IrType, Value};

    let main = module.funcs.iter().find(|f| !f.is_extern && f.name.ends_with(".Main"))?;
    let (name, ret, params) = (main.name.clone(), main.ret, main.params.clone());
    if params.is_empty() && matches!(ret, IrType::I32 | IrType::Void) {
        return Some((name, ret));
    }
    let takes_args = match params.as_slice() {
        [] => false,
        [p] if p.ty == IrType::Ptr && module.funcs.iter().any(|f| f.name == "ProgramArgs.Make") => true,
        _ => {
            eprintln!("error: `Main` takes `String[] args` or nothing");
            std::process::exit(1);
        }
    };
    let mut f = FunctionBuilder::new("$start", vec![], IrType::I32);
    let args = takes_args.then(|| f.call("ProgramArgs.Make", vec![], IrType::Ptr));
    let r = f.call(name, args.iter().cloned().collect(), ret);
    if let Some(a) = args {
        f.call("ProgramArgs.Delete", vec![a], IrType::Void);
    }
    let code = match ret {
        IrType::I32 => r,
        IrType::Int { bits: 64, .. } => f.cast(newbf_ir::CastKind::Trunc, r, IrType::I32),
        IrType::Int { bits: 32, .. } => r,
        IrType::Int { signed: true, .. } => f.cast(newbf_ir::CastKind::SExt, r, IrType::I32),
        IrType::Int { .. } => f.cast(newbf_ir::CastKind::ZExt, r, IrType::I32),
        IrType::Void => Value::int(0, IrType::I32),
        _ => {
            eprintln!("error: `Main` returns an integer or nothing");
            std::process::exit(1);
        }
    };
    f.ret(Some(code));
    module.add_function(f.finish());
    Some(("$start".into(), IrType::I32))
}

/// Emit a C `i32 main()` entry stub forwarding to the Beef entry point (a
/// lowered `*.Main` function) so the linked exe has the CRT-expected entry.
/// If the entry returns `int32`, its value becomes the exit code; otherwise
/// the stub returns 0.
fn add_main_stub(module: &mut newbf_ir::Module) {
    use newbf_ir::{FunctionBuilder, IrType, Value};

    let entry = program_entry(module);

    let mut f = FunctionBuilder::new("main", vec![], IrType::I32);
    let code = match entry {
        Some((name, ret)) => {
            let r = f.call(name, vec![], ret);
            if ret == IrType::I32 {
                r
            } else {
                Value::int(0, IrType::I32)
            }
        }
        None => Value::int(0, IrType::I32),
    };
    f.ret(Some(code));
    module.add_function(f.finish());
}

fn symbolicate_cmd(
    map: &str,
    input: Option<&str>,
    output: Option<&str>,
    runtime_base: Option<&str>,
) {
    use std::io::{Read, Write};

    let map_text = match std::fs::read_to_string(map) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("symbolicate: read {map}: {e}");
            std::process::exit(1);
        }
    };
    let rt_base = match runtime_base {
        None => None,
        Some(s) => match u64::from_str_radix(s.trim_start_matches("0x"), 16) {
            Ok(v) => Some(v),
            Err(e) => {
                eprintln!("symbolicate: --runtime-base `{s}` is not hex: {e}");
                std::process::exit(1);
            }
        },
    };
    let crash_text = match input {
        Some(p) => match std::fs::read_to_string(p) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("symbolicate: read {p}: {e}");
                std::process::exit(1);
            }
        },
        None => {
            let mut s = String::new();
            if let Err(e) = std::io::stdin().read_to_string(&mut s) {
                eprintln!("symbolicate: stdin: {e}");
                std::process::exit(1);
            }
            s
        }
    };
    match newbf_llvm::symbolicate(&crash_text, &map_text, rt_base) {
        Ok(out) => match output {
            Some(p) => {
                if let Err(e) = std::fs::write(p, out) {
                    eprintln!("symbolicate: write {p}: {e}");
                    std::process::exit(1);
                }
            }
            None => {
                let _ = std::io::stdout().write_all(out.as_bytes());
            }
        },
        Err(e) => {
            eprintln!("symbolicate: {e}");
            std::process::exit(1);
        }
    }
}

/// 1-based (line, column) of byte offset `lo` in `src`.
fn line_col(src: &str, lo: usize) -> (usize, usize) {
    let before = src.get(..lo.min(src.len())).unwrap_or("");
    let line = before.matches('\n').count() + 1;
    let col = before.len() - before.rfind('\n').map_or(0, |p| p + 1) + 1;
    (line, col)
}
