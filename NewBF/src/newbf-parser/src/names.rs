//! N49: the names that `#if` knows: the one place that decides them.
//!
//! A file knows three kinds of them, as upstream's does
//! (`IDEApp.SetupBeefProjectSettings`):
//!
//! * those of the configuration, the workspace and its project, and what `-D`
//!   adds: a [`Names`], which is one set for each project;
//! * those of the compiler ([`compiler_says`]): the machine and the platform of
//!   the target, and what is true of the code that is made;
//! * what the file itself `#define`s and `#undef`s, which go before both.
//!
//! A driver says with [`set_build`] what it makes, if that is not a `Debug`
//! build for `NEWBF_TARGET` or this machine. `newbf_sema::Workspace::set` says
//! which project each file is in. Both hold for the thread that says them, as
//! the projects do. Everything that reads a file asks [`names_of`]; nobody
//! gives the parser names, so nobody can forget to.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use newbf_lexer::FileId;

/// What is made.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Build {
    /// The LLVM triple it is for.
    pub target: String,
    /// `Debug`, `Release`, `Test`, or a configuration of the project's own.
    pub config: String,
    /// More names for every file, or fewer (`!NAME`): what `-D` takes.
    pub defines: Vec<String>,
}

impl Default for Build {
    /// A `Debug` build for `NEWBF_TARGET`, as an object is made for it, else for
    /// this machine.
    fn default() -> Build {
        let target = std::env::var("NEWBF_TARGET").ok().map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
        Build { target: target.unwrap_or_else(host), config: "Debug".into(), defines: Vec::new() }
    }
}

/// The triple of the machine that this runs on, as far as `#if` asks for it.
pub fn host() -> String {
    let system = match std::env::consts::OS {
        "macos" => "apple-macosx",
        "windows" => "pc-windows",
        "linux" => "unknown-linux",
        other => other,
    };
    format!("{}-{system}", std::env::consts::ARCH)
}

/// The platforms that upstream tells apart.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Platform {
    Windows,
    Linux,
    MacOs,
    Ios,
    Android,
    Wasm,
    None,
    Unknown,
}

impl Build {
    /// Upstream's `TargetTriple.GetPlatformType`.
    fn platform(&self) -> Platform {
        let mut linux = false;
        let mut none = false;
        for part in self.target.split('-') {
            match part.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.') {
                "linux" => linux = true,
                "windows" => return Platform::Windows,
                // (`darwin` is what LLVM calls a Mac.)
                "macosx" | "macos" | "darwin" => return Platform::MacOs,
                "ios" => return Platform::Ios,
                "android" | "androideabi" => return Platform::Android,
                "wasm" => return Platform::Wasm,
                "none" => none = true,
                _ => {}
            }
        }
        match (linux, none) {
            (true, _) => Platform::Linux,
            (_, true) => Platform::None,
            _ => Platform::Unknown,
        }
    }

    fn machine(&self) -> &'static str {
        let m = self.target.split('-').next().unwrap_or("");
        match m {
            "i386" | "i586" | "i686" | "x86" => "X86",
            "wasm32" => "WASM32",
            "wasm64" => "WASM64",
            _ if m.starts_with("arm64") || m.starts_with("aarch64") => "AARCH64",
            _ if m.starts_with("arm") || m.starts_with("thumb") => "ARM",
            _ => "X64",
        }
    }

    fn is_64(&self) -> bool {
        !matches!(self.machine(), "X86" | "WASM32" | "ARM")
    }

    /// What the target is called in `[Configs.Debug.Linux64]`.
    pub fn platform_name(&self) -> &'static str {
        match (self.platform(), self.is_64()) {
            (Platform::Windows, true) => "Win64",
            (Platform::Windows, false) => "Win32",
            (Platform::Linux, true) => "Linux64",
            (Platform::Linux, false) => "Linux32",
            (Platform::MacOs, _) => "macOS",
            (Platform::Ios, _) => "iOS",
            (Platform::Wasm, true) => "wasm64",
            (Platform::Wasm, false) => "wasm32",
            (Platform::Android, _) => "Android",
            _ => "none",
        }
    }

    /// The names that a configuration gives where nobody says which: upstream's
    /// `Project.SetupDefault`.
    pub fn default_names(config: &str) -> Vec<&'static str> {
        let has = |w: &str| config.contains(w);
        let mut all = Vec::new();
        if has("Release") {
            all.push("RELEASE");
        }
        if has("Debug") || has("Paranoid") {
            all.push("DEBUG");
        }
        if has("Paranoid") {
            all.push("PARANOID");
        }
        if has("Test") {
            all.push("TEST");
        }
        all
    }
}

static RUNTIME_CHECKS: AtomicBool = AtomicBool::new(false);

/// Whether the programs read from here on check their indices and their casts:
/// `newbf_sema::set_bounds_checks` says it.
pub fn set_runtime_checks(on: bool) {
    RUNTIME_CHECKS.store(on, Ordering::Relaxed);
}

/// Whether the compiler defines `name` for `b`: what of upstream's
/// `GetBeefPreprocessorMacros` is true of the code that NewBF makes.
/// `docs/GUIDE.md` has the list, with those that are not and why.
fn compiler_says(b: &Build, name: &str) -> bool {
    let Some(rest) = name.strip_prefix("BF_") else { return false };
    match rest {
        "LITTLE_ENDIAN" => true,
        "64_BIT" => b.is_64(),
        "32_BIT" => !b.is_64(),
        // (A `String` and a `StringView` have their length in 64 bits.)
        "LARGE_STRINGS" => b.is_64(),
        "RUNTIME_CHECKS" | "DYNAMIC_CAST_CHECK" => RUNTIME_CHECKS.load(Ordering::Relaxed),
        _ => {
            if let Some(m) = rest.strip_prefix("MACHINE_") {
                return m == b.machine();
            }
            let Some(p) = rest.strip_prefix("PLATFORM_") else { return false };
            match b.platform() {
                Platform::Windows => p == "WINDOWS",
                Platform::Linux => p == "LINUX",
                Platform::MacOs => p == "MACOS",
                Platform::Ios => p == "IOS",
                Platform::Android => p == "ANDROID",
                Platform::Wasm => p == "WASM",
                Platform::None => p == "NONE",
                Platform::Unknown => false,
            }
        }
    }
}

/// The names of one project, without the compiler's.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct Names(Arc<BTreeSet<String>>);

impl Names {
    /// Of these in their order; `!NAME` takes one away that came before it
    /// (upstream's `DefinesSet`).
    pub fn of<S: AsRef<str>>(all: impl IntoIterator<Item = S>) -> Names {
        let mut set = BTreeSet::new();
        for n in all {
            let n = n.as_ref();
            match n.strip_prefix('!') {
                Some(gone) => drop(set.remove(gone)),
                None if n.is_empty() => {}
                None => drop(set.insert(n.to_string())),
            }
        }
        Names(Arc::new(set))
    }

    /// Those of a file that no project has, in `b`.
    pub fn of_build(b: &Build) -> Names {
        let test = b.config.contains("Test").then_some("BF_TEST_BUILD");
        Names::of(Build::default_names(&b.config).into_iter().chain(b.defines.iter().map(String::as_str)).chain(test))
    }

    /// Those that were said; not the compiler's.
    pub fn iter(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(String::as_str)
    }
}

struct State {
    build: Build,
    /// Those of a file that is in no project, and of the corlib's.
    rest: Names,
    of: HashMap<u32, Names>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn with<T>(f: impl FnOnce(&mut State) -> T) -> T {
    STATE.with(|s| {
        f(s.borrow_mut().get_or_insert_with(|| {
            let build = Build::default();
            State { rest: Names::of_build(&build), build, of: HashMap::new() }
        }))
    })
}

/// Say what is made from here on, on this thread. It comes before anything is
/// read: before `Workspace::of`, too.
pub fn set_build(build: Build) {
    with(|s| *s = State { rest: Names::of_build(&build), build, of: HashMap::new() });
}

/// What is made.
pub fn build() -> Build {
    with(|s| s.build.clone())
}

/// Say which names each file has; `rest` are those of any other, and of the
/// corlib's files. `None`: those of the build.
pub fn set_names(rest: Option<Names>, files: impl IntoIterator<Item = (FileId, Names)>) {
    with(|s| {
        s.rest = rest.unwrap_or_else(|| Names::of_build(&s.build));
        s.of = files.into_iter().map(|(f, n)| (f.0, n)).collect();
    });
}

/// The same of one more file, or of one again: for a program that stays and
/// whose files change.
pub fn set_names_of(file: FileId, names: Names) {
    with(|s| s.of.insert(file.0, names));
}

/// The names of a file.
pub fn names_of(file: FileId) -> Names {
    with(|s| s.of.get(&file.0).unwrap_or(&s.rest).clone())
}

/// The names that a file begins with, and what it makes of them.
pub(crate) struct Known {
    build: Build,
    names: Names,
    own: HashMap<String, bool>,
}

impl Known {
    pub fn new(names: Names) -> Known {
        Known { build: build(), names, own: HashMap::new() }
    }

    pub fn has(&self, name: &str) -> bool {
        self.own.get(name).copied().unwrap_or_else(|| self.names.0.contains(name) || compiler_says(&self.build, name))
    }

    pub fn set(&mut self, name: &str, on: bool) {
        self.own.insert(name.to_string(), on);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn says(target: &str, names: &[&str]) -> Vec<bool> {
        let b = Build { target: target.into(), ..Build::default() };
        names.iter().map(|n| compiler_says(&b, n)).collect()
    }

    #[test]
    fn the_target_is_not_the_host() {
        let of = ["BF_PLATFORM_LINUX", "BF_PLATFORM_MACOS", "BF_PLATFORM_WINDOWS", "BF_MACHINE_X64", "BF_MACHINE_AARCH64", "BF_64_BIT"];
        assert_eq!(says("x86_64-unknown-linux-musl", &of), [true, false, false, true, false, true]);
        assert_eq!(says("aarch64-unknown-linux-musl", &of), [true, false, false, false, true, true]);
        assert_eq!(says("arm64-apple-macosx15.0.0", &of), [false, true, false, false, true, true]);
        assert_eq!(says("aarch64-apple-darwin24.1.0", &of), [false, true, false, false, true, true]);
        assert_eq!(says("x86_64-pc-windows-msvc", &of), [false, false, true, true, false, true]);
        assert_eq!(says("i686-unknown-linux-gnu", &of), [true, false, false, false, false, false]);
        assert_eq!(says("aarch64-none-linux-android", &["BF_PLATFORM_ANDROID", "BF_PLATFORM_LINUX"]), [true, false]);
        let name = |t: &str| Build { target: t.into(), ..Build::default() }.platform_name();
        assert_eq!(["x86_64-unknown-linux-musl", "arm64-apple-macosx", "x86_64-pc-windows-msvc", &host()].map(name)[..3], ["Linux64", "macOS", "Win64"]);
    }

    #[test]
    fn what_takes_a_name_away() {
        let n = Names::of(["A", "B", "!A", "!C", "C"]);
        assert_eq!(n.iter().collect::<Vec<_>>(), ["B", "C"]);
        let of = |c: &str, d: &[&str]| {
            let b = Build { config: c.into(), defines: d.iter().map(|s| s.to_string()).collect(), ..Build::default() };
            Names::of_build(&b).iter().map(str::to_string).collect::<Vec<_>>()
        };
        assert_eq!(of("Debug", &["X"]), ["DEBUG", "X"]);
        assert_eq!(of("Release", &[]), ["RELEASE"]);
        assert_eq!(of("Paranoid", &["!DEBUG"]), ["PARANOID"]);
        assert_eq!(of("Test", &[]), ["BF_TEST_BUILD", "TEST"]);
        assert!(of("Mine", &[]).is_empty());
    }
}
