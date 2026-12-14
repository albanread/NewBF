//! N46: the projects of a folder: upstream's `BeefProj.toml` and
//! `BeefSpace.toml`, as much of them as says which files a program is made of.
//!
//! A project is a folder with a `BeefProj.toml`; its files are those in its
//! `src` (or in all of it, where it has none, but for what another project's
//! folder holds), and `Dependencies` names the projects it uses. Where one of
//! those is, the workspace's `Projects` says, or it is a folder of its name
//! beside this one, or in it. `corlib` is ours.
//!
//! N47: the workspace is the one in the folder the program is read from, or the
//! nearest above it that has the project. What none of them has is looked for in
//! the folders that the environment variable `NEWBF_LIBS` lists, at any depth, as
//! upstream looks in its `BeefLibs` (`UnversionedLibDirs` of its
//! `BeefConfig.toml`). A project of the kind `CustomBuild` has no Beef in it.
//!
//! N49: and which names `#if` knows in the files of each project ([`names`]).

use std::path::{Path, PathBuf};

use newbf_lexer::FileId;
use newbf_parser::names::{self, Build, Names};

use crate::toml::Toml;

/// The files of a program, its own project's last.
pub struct Workspace {
    pub files: Vec<PathBuf>,
    /// The project of each file, from 1.
    pub of: Vec<u16>,
    /// What each project depends on (project 0 is the corlib).
    pub needs: Vec<Vec<u16>>,
    /// The names that `#if` knows in each project's files, beside the
    /// compiler's (project 0 is the corlib).
    pub names: Vec<Names>,
}

impl Workspace {
    /// The program of the project in `dir`, or of the one that a workspace
    /// there starts; `None` where there is neither. For what is made now
    /// (`newbf_parser::names::set_build`).
    pub fn of(dir: &Path) -> Result<Option<Workspace>, String> {
        let given = dir;
        let dir = match named(dir, "BeefProj.toml") {
            Some(_) => dir.to_path_buf(),
            None => {
                if named(dir, "BeefSpace.toml").is_none() {
                    return Ok(None);
                }
                let space = toml(dir, "BeefSpace.toml");
                let start = space.at("Workspace").get("StartupProject").or(space.get("StartupProject")).and_then(Toml::text);
                let Some(start) = start else {
                    return Err(format!("{}: no StartupProject", dir.join("BeefSpace.toml").display()));
                };
                find(dir, start).ok_or_else(|| format!("the project \"{start}\" is not in {}", dir.display()))?
            }
        };
        let mut all = Found { spaces: spaces_above(&dir), libs: libraries(), ..Default::default() };
        all.add(&dir, None)?;
        if all.done.len() > 60 {
            return Err(format!("{} projects: NewBF takes 60 at most", all.done.len()));
        }
        let space = if named(given, "BeefSpace.toml").is_some() { Some(given) } else { all.spaces.iter().find(|s| lists(s, &dir)).map(PathBuf::as_path) };
        let space = space.map_or(Toml::read(""), |s| toml(s, "BeefSpace.toml"));
        let names = names_in(&space, &all.done, &names::build());
        let mut w = Workspace { files: Vec::new(), of: Vec::new(), needs: vec![Vec::new()], names };
        for (i, (dir, needs)) in all.done.into_iter().enumerate() {
            if !custom(&dir) {
                let src = dir.join("src");
                if src.is_dir() { bf_files(&src, &mut w.files) } else { own_files(&dir, &mut w.files) }
            }
            w.of.resize(w.files.len(), i as u16 + 1);
            w.needs.push(needs);
        }
        Ok(Some(w))
    }

    /// The folder of the project that `file` is in: the nearest above it.
    pub fn around(file: &Path) -> Option<PathBuf> {
        file.ancestors().skip(1).find(|d| named(d, "BeefProj.toml").is_some()).map(Path::to_path_buf)
    }

    /// The nearest folder above `file` that has a workspace.
    pub fn space_above(file: &Path) -> Option<PathBuf> {
        file.ancestors().skip(1).find(|d| named(d, "BeefSpace.toml").is_some()).map(Path::to_path_buf)
    }

    /// Have the files' members told apart by their projects, and each file
    /// read with the names of its own.
    pub fn set(&self) {
        let files: Vec<(FileId, u16)> = self.of.iter().enumerate().map(|(i, p)| (FileId(i as u32), *p)).collect();
        crate::projects::set_projects(&files, &self.needs);
        names::set_names(self.names.first().cloned(), files.iter().filter_map(|(f, p)| Some((*f, self.names.get(*p as usize)?.clone()))));
    }
}

/// The names of each project of `all`, the corlib's first, in the order in which
/// upstream adds them (`IDEApp.SetupBeefProjectSettings`): the project's, those
/// of its configuration, the workspace's, those of the workspace's, what `-D`
/// says. `!NAME` takes one away.
fn names_in(space: &Toml, all: &[(PathBuf, Vec<u16>)], b: &Build) -> Vec<Names> {
    let platform = b.platform_name();
    let here = space.at("Configs").at(&b.config).at(platform);
    let test = here.at("BuildKind").text().map_or(b.config.contains("Test"), |k| k == "Test");
    let called: Vec<String> = all.iter().map(|(dir, _)| project_name(dir, space)).collect();
    let one = |name: &str, dir: Option<(usize, &Path)>| -> Names {
        let project = dir.map_or(Toml::read(""), |(_, d)| toml(d, "BeefProj.toml"));
        // Which configuration of the project is made.
        let start = dir.is_some_and(|(i, _)| i + 1 == all.len());
        let of_tests = project.at("Project").at("TargetType").text() == Some("BeefTest");
        let usual = if b.config.contains("Test") && !start && !of_tests { "Debug" } else { &b.config };
        let selected = here.at("ConfigSelections").at(name);
        let config = selected.at("Config").text().filter(|c| project.at("Configs").get(c).is_some());
        let platform = config.and_then(|_| selected.at("Platform").text()).unwrap_or(platform);
        let config = config.unwrap_or(usual);
        let mut said: Vec<String> = Vec::new();
        let mut add = |t: &Toml| said.extend(t.texts().into_iter().map(str::to_string));
        add(project.at("Project").at("ProcessorMacros"));
        match project.at("Configs").at(config).at(platform).get("PreprocessorMacros") {
            Some(own) => add(own),
            // (Those that a configuration has that says nothing of them.)
            None => said.extend(Build::default_names(config).into_iter().map(str::to_string)),
        }
        let mut add = |t: &Toml| said.extend(t.texts().into_iter().map(str::to_string));
        add(space.at("Workspace").at("PreprocessorMacros"));
        add(here.at("PreprocessorMacros"));
        said.extend(b.defines.iter().cloned());
        if test {
            said.push("BF_TEST_BUILD".into());
        }
        // `BF_DEPENDS_LIB` of each that it needs, through any number of steps.
        if let Some((i, _)) = dir {
            let (mut open, mut seen) = (all[i].1.clone(), vec![false; all.len() + 1]);
            while let Some(p) = open.pop() {
                let p = p as usize;
                if !std::mem::replace(&mut seen[p], true) {
                    said.push(depends(&called[p - 1]));
                    open.extend(&all[p - 1].1);
                }
            }
            said.push(depends("corlib"));
        }
        Names::of(said)
    };
    let mut names = vec![one("corlib", None)];
    names.extend(all.iter().enumerate().map(|(i, (dir, _))| one(&called[i], Some((i, dir)))));
    names
}

fn depends(project: &str) -> String {
    let name = project.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_uppercase() } else { '_' });
    "BF_DEPENDS_".chars().chain(name).collect()
}

/// What the project in `dir` is called: as its own file says, else as its
/// folder is.
fn project_name(dir: &Path, space: &Toml) -> String {
    let own = toml(dir, "BeefProj.toml");
    let folder = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let said = own.at("Project").at("Name").text().unwrap_or(&folder);
    // (The workspace may know it by its folder.)
    let projects = space.at("Projects");
    if projects.get(said).is_none() && projects.get(&folder).is_some() { folder } else { said.to_string() }
}

/// Whether the workspace in `space` has the project in `dir`.
fn lists(space: &Path, dir: &Path) -> bool {
    let same = |p: PathBuf| p.canonicalize().is_ok_and(|p| dir.canonicalize().is_ok_and(|d| d == p));
    toml(space, "BeefSpace.toml").at("Projects").table().iter().any(|(_, at)| at.at("Path").text().is_some_and(|p| same(space.join(p))))
}

/// The file `name` in `dir`.
fn toml(dir: &Path, name: &str) -> Toml {
    Toml::read(&named(dir, name).and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default())
}

/// The projects found, each after those it needs, with what it depends on.
#[derive(Default)]
struct Found {
    done: Vec<(PathBuf, Vec<u16>)>,
    open: Vec<PathBuf>,
    /// The folders above with a workspace, the nearest first.
    spaces: Vec<PathBuf>,
    /// The folders of libraries.
    libs: Vec<PathBuf>,
}

impl Found {
    /// The number of the project in `dir`, that `by` names.
    fn add(&mut self, dir: &Path, by: Option<&Path>) -> Result<u16, String> {
        let dir = dir.canonicalize().map_err(|e| format!("{}: {e}", dir.display()))?;
        if let Some(i) = self.done.iter().position(|d| d.0 == dir) {
            return Ok(i as u16 + 1);
        }
        if self.open.contains(&dir) {
            return Err(format!("{} and {} need each other", dir.display(), by.unwrap_or(&dir).display()));
        }
        self.open.push(dir.clone());
        let file = named(&dir, "BeefProj.toml").unwrap_or_else(|| dir.join("BeefProj.toml"));
        let text = Toml::read(&std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", dir.join("BeefProj.toml").display()))?);
        let mut needs = Vec::new();
        // (What a build of other languages needs is none of ours.)
        for (name, at) in if custom(&dir) { &[] } else { text.at("Dependencies").table() } {
            if matches!(name.as_str(), "corlib" | "minlib") {
                continue;
            }
            let there = at.at("Path").text().map(|p| dir.join(p)).filter(|d| named(d, "BeefProj.toml").is_some());
            let dep = there
                .or_else(|| find(&dir, name))
                .or_else(|| self.spaces.iter().find_map(|up| find(up, name)))
                .or_else(|| dir.parent().and_then(|up| find(up, name)))
                .or_else(|| self.libs.iter().find_map(|l| library(l, name, 0)))
                .ok_or_else(|| {
                    format!(
                        "{}: the project `{name}` it depends on is not in this workspace, nor in a folder of libraries (`NEWBF_LIBS` names those)",
                        dir.join("BeefProj.toml").display()
                    )
                })?;
            needs.push(self.add(&dep, Some(&dir))?);
        }
        self.done.push((dir, needs));
        Ok(self.done.len() as u16)
    }
}

/// The folders from `dir` up that have a `BeefSpace.toml`.
fn spaces_above(dir: &Path) -> Vec<PathBuf> {
    let Ok(dir) = dir.canonicalize() else { return Vec::new() };
    dir.ancestors().filter(|d| named(d, "BeefSpace.toml").is_some()).map(Path::to_path_buf).collect()
}

/// The folders that `NEWBF_LIBS` lists.
fn libraries() -> Vec<PathBuf> {
    std::env::var_os("NEWBF_LIBS").map_or(Vec::new(), |l| std::env::split_paths(&l).filter(|p| !p.as_os_str().is_empty()).collect())
}

/// The project in the folder `name` at some depth in `dir`, the nearest first.
fn library(dir: &Path, name: &str, depth: u32) -> Option<PathBuf> {
    let here = dir.join(name);
    if named(&here, "BeefProj.toml").is_some() {
        return Some(here);
    }
    let mut inner: Vec<PathBuf> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    inner.sort();
    inner.iter().filter(|_| depth < 6).find_map(|d| library(d, name, depth + 1))
}

/// Whether the project in `dir` is built by commands of its own.
fn custom(dir: &Path) -> bool {
    toml(dir, "BeefProj.toml").at("Project").at("TargetType").text() == Some("CustomBuild")
}

/// The `.bf` files of a project without a `src`: those of the projects in it are
/// their own.
fn own_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut all = Vec::new();
    bf_files(dir, &mut all);
    let theirs = |p: &Path| p.ancestors().skip(1).take_while(|d| *d != dir).any(|d| named(d, "BeefProj.toml").is_some());
    out.extend(all.into_iter().filter(|p| !theirs(p)));
}

/// The project `name` of the workspace in `dir`.
fn find(dir: &Path, name: &str) -> Option<PathBuf> {
    let said = toml(dir, "BeefSpace.toml").at("Projects").at(name).at("Path").text().map(|p| dir.join(p));
    said.into_iter().chain([dir.join(name)]).find(|d| named(d, "BeefProj.toml").is_some())
}

/// The file `name` in `dir`, or the same with RISC OS's type of a text after it.
fn named(dir: &Path, name: &str) -> Option<PathBuf> {
    [dir.join(name), dir.join(format!("{name},fff"))].into_iter().find(|p| p.is_file())
}

/// Whether a file of this name is Beef: `Name.bf`, or with RISC OS's type.
pub fn is_beef(name: &str) -> bool {
    name.ends_with(".bf") || name.ends_with(",a8d")
}

/// The `.bf` files under `dir`, in the order of their names; those too that
/// RISC OS's type of a Beef file is written after (`Name,a8d`, `Name.bf,a8d`).
pub fn bf_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut all: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
    all.sort();
    for p in all {
        if p.is_dir() {
            bf_files(&p, out);
        } else if p.to_str().is_some_and(is_beef) {
            out.push(p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_with_a_type_after_them() {
        let dir = std::env::temp_dir().join(format!("newbf-typed-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("BeefProj.toml,fff"), "FileVersion = 1\n").unwrap();
        for name in ["Main.bf,a8d", "Other,a8d", "Plain.bf", "Notes,fff"] {
            std::fs::write(dir.join("src").join(name), "").unwrap();
        }
        let found = Workspace::of(&dir);
        std::fs::remove_dir_all(&dir).unwrap();
        let names: Vec<_> = found.unwrap().unwrap().files.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["Main.bf,a8d", "Other,a8d", "Plain.bf"]);
    }

    /// `name` with a `BeefProj.toml` of `text` and a file of its own name in
    /// its `src`.
    fn project(root: &Path, name: &str, text: &str) {
        let dir = root.join(name);
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("BeefProj.toml"), text).unwrap();
        std::fs::write(dir.join("src").join(format!("{}.bf", dir.file_name().unwrap().to_string_lossy())), "").unwrap();
    }

    fn names(w: Result<Option<Workspace>, String>) -> Result<Vec<String>, String> {
        Ok(w?.unwrap().files.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect())
    }

    #[test]
    fn a_project_of_the_workspace_above_and_of_the_libraries() {
        let root = std::env::temp_dir().join(format!("newbf-above-{}", std::process::id()));
        project(&root, "tools/deep/App", "Dependencies = {corlib = \"*\", Near = \"*\", Far = \"*\"}\n");
        project(&root, "other/Near", "FileVersion = 1\n");
        project(&root, "libs/sub/Far", "Dependencies = {Near = \"*\"}\n");
        std::fs::write(root.join("BeefSpace.toml"), "Projects = {App = {Path = \"tools/deep/App\"}, Near = {Path = \"other/Near\"}}\n").unwrap();
        let app = root.join("tools/deep/App");
        let without = Workspace::of(&app).map(|_| ());
        let mut found = Found { spaces: spaces_above(&app), libs: vec![root.join("libs")], ..Default::default() };
        let all = found.add(&app, None);
        let order: Vec<_> = found.done.iter().map(|d| d.0.file_name().unwrap().to_string_lossy().into_owned()).collect();
        std::fs::remove_dir_all(&root).unwrap();
        assert!(without.is_err_and(|e| e.contains("`Far`") && e.contains("NEWBF_LIBS")));
        assert_eq!(all, Ok(3));
        assert_eq!(order, ["Near", "Far", "App"]);
    }

    #[test]
    fn a_project_without_src_leaves_the_files_of_others() {
        let root = std::env::temp_dir().join(format!("newbf-nosrc-{}", std::process::id()));
        project(&root, "Tests", "FileVersion = 1\n");
        std::fs::create_dir_all(root.join("more")).unwrap();
        std::fs::write(root.join("more/Mine.bf"), "").unwrap();
        std::fs::write(root.join("BeefProj.toml"), "FileVersion = 1\n").unwrap();
        let mine = names(Workspace::of(&root));
        std::fs::write(root.join("BeefProj.toml"), "Dependencies = {Nowhere = \"*\"}\n[Project]\nTargetType = \"CustomBuild\"\n").unwrap();
        let custom = names(Workspace::of(&root));
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(mine.unwrap(), ["Mine.bf"]);
        assert!(custom.unwrap().is_empty());
    }

    /// The names of each project in the workspace of `files`, as (name, names).
    fn names_of(files: &[(&str, &str)], open: &str, b: Build) -> Vec<(String, String)> {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("newbf-names-{}-{n}", std::process::id()));
        for (name, text) in files {
            match name.strip_suffix('/') {
                Some(p) => project(&root, p, text),
                None => std::fs::write(root.join(name), text).unwrap(),
            }
        }
        newbf_parser::names::set_build(b);
        let w = Workspace::of(&root.join(open));
        newbf_parser::names::set_build(Build::default());
        std::fs::remove_dir_all(&root).unwrap();
        let w = w.unwrap().unwrap();
        let text = |n: &Names| n.iter().collect::<Vec<_>>().join(" ");
        let mut all = vec![("corlib".to_string(), text(&w.names[0]))];
        all.extend(w.files.iter().zip(&w.of).map(|(f, p)| (f.file_stem().unwrap().to_string_lossy().into_owned(), text(&w.names[*p as usize]))));
        all
    }

    fn build(config: &str, defines: &[&str]) -> Build {
        Build { target: "x86_64-unknown-linux-musl".into(), config: config.into(), defines: defines.iter().map(|s| s.to_string()).collect() }
    }

    #[test]
    fn each_project_has_its_own_names() {
        let files = [
            ("Lib/", "[Project]\nName = \"Lib\"\nProcessorMacros = [\"ALWAYS\"]\n[Configs.Debug.Linux64]\nPreprocessorMacros = [\n\t\"OWN\", # no DEBUG\n\t\"GONE\"\n]\n[Configs.Debug.Win64]\nPreprocessorMacros = [\"WIN\"]\n[Configs.Small.Linux64]\nPreprocessorMacros = []\n"),
            ("App/", "Dependencies = {corlib = \"*\", Lib = \"*\"}\n[Configs.Release.Linux64]\nOther = 1\n"),
            ("BeefSpace.toml", "Projects = {App = {Path = \"App\"}, Lib = {Path = \"Lib\"}}\n[Workspace]\nStartupProject = \"App\"\nPreprocessorMacros = [\"SPACE\", \"!GONE\"]\n[Configs.Debug.Linux64]\nPreprocessorMacros = [\"HERE\"]\n[Configs.Release.Linux64.ConfigSelections.Lib]\nConfig = \"Small\"\n"),
        ];
        let of = |open: &str, b: Build| names_of(&files, open, b).into_iter().map(|(_, n)| n).collect::<Vec<_>>();
        let debug = ["DEBUG HERE SPACE", "ALWAYS BF_DEPENDS_CORLIB HERE OWN SPACE", "BF_DEPENDS_CORLIB BF_DEPENDS_LIB DEBUG HERE SPACE"];
        assert_eq!(of("", build("Debug", &[])), debug);
        // (The workspace is found from the project too.)
        assert_eq!(of("App", build("Debug", &[])), debug);
        // A platform of its own; `-D` is for all of them, and last.
        let win = Build { target: "x86_64-pc-windows-msvc".into(), ..build("Debug", &["MORE", "!SPACE"]) };
        assert_eq!(of("", win), ["DEBUG MORE", "ALWAYS BF_DEPENDS_CORLIB MORE WIN", "BF_DEPENDS_CORLIB BF_DEPENDS_LIB DEBUG MORE"]);
        // A configuration that another one is chosen for; an empty list is a list.
        assert_eq!(of("", build("Release", &[])), ["RELEASE SPACE", "ALWAYS BF_DEPENDS_CORLIB SPACE", "BF_DEPENDS_CORLIB BF_DEPENDS_LIB RELEASE SPACE"]);
    }

    #[test]
    fn a_test_build_tests_the_first_project() {
        let files = [
            ("Lib/", ""),
            ("My-Tests/", "Dependencies = {Lib = \"*\"}\n[Project]\nTargetType = \"BeefTest\"\n"),
            ("App/", "Dependencies = {Lib = \"*\", \"My-Tests\" = \"*\"}\n"),
        ];
        let all = names_of(&files, "App", build("Test", &[]));
        assert_eq!(all.iter().map(|(n, a)| format!("{n}: {a}")).collect::<Vec<_>>(), [
            "corlib: BF_TEST_BUILD DEBUG",
            "Lib: BF_DEPENDS_CORLIB BF_TEST_BUILD DEBUG",
            "My-Tests: BF_DEPENDS_CORLIB BF_DEPENDS_LIB BF_TEST_BUILD TEST",
            "App: BF_DEPENDS_CORLIB BF_DEPENDS_LIB BF_DEPENDS_MY_TESTS BF_TEST_BUILD TEST",
        ]);
    }
}
