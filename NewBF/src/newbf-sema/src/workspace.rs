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

use std::path::{Path, PathBuf};

use newbf_lexer::FileId;

/// The files of a program, its own project's last.
pub struct Workspace {
    pub files: Vec<PathBuf>,
    /// The project of each file, from 1.
    pub of: Vec<u16>,
    /// What each project depends on (project 0 is the corlib).
    pub needs: Vec<Vec<u16>>,
}

impl Workspace {
    /// The program of the project in `dir`, or of the one that a workspace
    /// there starts; `None` where there is neither.
    pub fn of(dir: &Path) -> Result<Option<Workspace>, String> {
        let dir = match named(dir, "BeefProj.toml") {
            Some(_) => dir.to_path_buf(),
            None => {
                let Some(space) = named(dir, "BeefSpace.toml").and_then(|p| std::fs::read_to_string(p).ok()) else { return Ok(None) };
                let Some(start) = value(&space, "StartupProject") else {
                    return Err(format!("{}: no StartupProject", dir.join("BeefSpace.toml").display()));
                };
                find(dir, start.trim_matches('"')).ok_or_else(|| format!("the project {start} is not in {}", dir.display()))?
            }
        };
        let mut all = Found { spaces: spaces_above(&dir), libs: libraries(), ..Default::default() };
        all.add(&dir, None)?;
        let mut w = Workspace { files: Vec::new(), of: Vec::new(), needs: vec![Vec::new()] };
        if all.done.len() > 60 {
            return Err(format!("{} projects: NewBF takes 60 at most", all.done.len()));
        }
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

    /// Have the files' members told apart by their projects.
    pub fn set(&self) {
        let files: Vec<(FileId, u16)> = self.of.iter().enumerate().map(|(i, p)| (FileId(i as u32), *p)).collect();
        crate::projects::set_projects(&files, &self.needs);
    }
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
        let text = std::fs::read_to_string(named(&dir, "BeefProj.toml").unwrap_or_else(|| dir.join("BeefProj.toml"))).map_err(|e| format!("{}: {e}", dir.join("BeefProj.toml").display()))?;
        let mut needs = Vec::new();
        // (What a build of other languages needs is none of ours.)
        for (name, at) in if custom(&dir) { Vec::new() } else { table(&text, "Dependencies") } {
            if matches!(name.as_str(), "corlib" | "minlib") {
                continue;
            }
            let there = path_of(&at).map(|p| dir.join(p)).filter(|d| named(d, "BeefProj.toml").is_some());
            let dep = there
                .or_else(|| find(&dir, &name))
                .or_else(|| self.spaces.iter().find_map(|up| find(up, &name)))
                .or_else(|| dir.parent().and_then(|up| find(up, &name)))
                .or_else(|| self.libs.iter().find_map(|l| library(l, &name, 0)))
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
    let text = named(dir, "BeefProj.toml").and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
    value(&text, "TargetType").is_some_and(|t| t.trim_matches('"') == "CustomBuild")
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
    let space = named(dir, "BeefSpace.toml").and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
    let said = table(&space, "Projects").into_iter().find(|(n, _)| n == name).and_then(|(_, at)| path_of(&at)).map(|p| dir.join(p));
    said.into_iter().chain([dir.join(name)]).find(|d| named(d, "BeefProj.toml").is_some())
}

/// The file `name` in `dir`, or the same with RISC OS's type of a text after it.
fn named(dir: &Path, name: &str) -> Option<PathBuf> {
    [dir.join(name), dir.join(format!("{name},fff"))].into_iter().find(|p| p.is_file())
}

fn path_of(at: &str) -> Option<String> {
    at.trim().starts_with('{').then(|| pairs(at).into_iter().find(|(k, _)| k == "Path").map(|(_, p)| p.trim_matches('"').to_string()))?
}

/// What the line `key = …` says.
fn value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines().find_map(|l| l.trim().strip_prefix(key)?.trim_start().strip_prefix('=').map(str::trim))
}

/// The table `key`: `key = {A = …, B = …}`, or the lines below `[key]`.
fn table(text: &str, key: &str) -> Vec<(String, String)> {
    if let Some(v) = value(text, key) {
        return pairs(v);
    }
    let head = format!("[{key}]");
    let lines = text.lines().map(str::trim).skip_while(|l| *l != head).skip(1);
    lines.take_while(|l| !l.starts_with('[')).flat_map(|l| pairs(&format!("{{{l}}}"))).collect()
}

/// The parts of `{A = …, B = {…}}`.
fn pairs(text: &str) -> Vec<(String, String)> {
    let text = text.trim();
    let Some(inner) = text.strip_prefix('{').and_then(|t| t.rsplit_once('}')).map(|t| t.0) else { return Vec::new() };
    let (mut parts, mut deep, mut quoted) = (vec![String::new()], 0, false);
    for c in inner.chars() {
        match c {
            '"' => quoted = !quoted,
            '{' | '[' if !quoted => deep += 1,
            '}' | ']' if !quoted => deep -= 1,
            ',' if !quoted && deep == 0 => {
                parts.push(String::new());
                continue;
            }
            '#' if !quoted && deep == 0 => break,
            _ => {}
        }
        if let Some(p) = parts.last_mut() {
            p.push(c);
        }
    }
    parts.iter().filter_map(|p| p.split_once('=')).map(|(k, v)| (k.trim().trim_matches('"').to_string(), v.trim().to_string())).collect()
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

    #[test]
    fn the_tables_of_a_project_file() {
        let text = "FileVersion = 1\nDependencies = {corlib = \"*\", LibA = {Path = \"../A, B\"}, \"Beef.Linq\" = \"*\"}\n\n[Project]\nName = \"T\"\n";
        let all = table(text, "Dependencies");
        assert_eq!(all.iter().map(|p| p.0.as_str()).collect::<Vec<_>>(), ["corlib", "LibA", "Beef.Linq"]);
        assert_eq!(path_of(&all[1].1).as_deref(), Some("../A, B"));
        assert_eq!(path_of(&all[0].1), None);
        assert_eq!(value(text, "Name"), Some("\"T\""));
        let below = table("[Dependencies]\ncorlib = \"*\" # ours\nLibA = \"*\"\n\n[Project]\nX = 1\n", "Dependencies");
        assert_eq!(below.len(), 2);
        assert_eq!(below[0].1, "\"*\"");
    }
}
