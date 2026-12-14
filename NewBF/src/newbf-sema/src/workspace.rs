//! N46: the projects of a folder: upstream's `BeefProj.toml` and
//! `BeefSpace.toml`, as much of them as says which files a program is made of.
//!
//! A project is a folder with a `BeefProj.toml`; its files are those in its
//! `src` (or in all of it, where it has none), and `Dependencies` names the
//! projects it uses. Where one of those is, the workspace's `Projects` says, or
//! it is a folder of its name beside this one, or in it. `corlib` is ours.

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
        let mut all = Found::default();
        all.add(&dir, None)?;
        let mut w = Workspace { files: Vec::new(), of: Vec::new(), needs: vec![Vec::new()] };
        if all.done.len() > 60 {
            return Err(format!("{} projects: NewBF takes 60 at most", all.done.len()));
        }
        for (i, (dir, needs)) in all.done.into_iter().enumerate() {
            let src = dir.join("src");
            bf_files(if src.is_dir() { &src } else { &dir }, &mut w.files);
            w.of.resize(w.files.len(), i as u16 + 1);
            w.needs.push(needs);
        }
        Ok(Some(w))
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
        for (name, at) in table(&text, "Dependencies") {
            if matches!(name.as_str(), "corlib" | "minlib") {
                continue;
            }
            let there = path_of(&at).map(|p| dir.join(p)).filter(|d| named(d, "BeefProj.toml").is_some());
            let dep = there
                .or_else(|| find(&dir, &name))
                .or_else(|| dir.parent().and_then(|up| find(up, &name)))
                .ok_or_else(|| format!("{}: the project `{name}` it depends on is not in this workspace", dir.join("BeefProj.toml").display()))?;
            needs.push(self.add(&dep, Some(&dir))?);
        }
        self.done.push((dir, needs));
        Ok(self.done.len() as u16)
    }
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

/// The `.bf` files under `dir`, in the order of their names; those too that
/// RISC OS's type of a Beef file is written after (`Name,a8d`, `Name.bf,a8d`).
pub fn bf_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut all: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
    all.sort();
    for p in all {
        if p.is_dir() {
            bf_files(&p, out);
        } else if p.to_str().is_some_and(|n| n.ends_with(".bf") || n.ends_with(",a8d")) {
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
