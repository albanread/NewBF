//! The corlib's files, where an editor can open them: the compiler has them in
//! itself, and one is written when it is asked for.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use newbf_sema::ask::corlib;

/// The folder that has them, if somebody put them there.
fn given() -> Option<PathBuf> {
    std::env::var_os("NEWBF_CORLIB_DIR").filter(|d| !d.is_empty()).map(PathBuf::from)
}

/// Ours, in the user's cache: another for each corlib.
fn cache() -> Option<PathBuf> {
    static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
    DIR.get_or_init(|| {
        let var = |n: &str| std::env::var_os(n).map(PathBuf::from).filter(|p| p.is_absolute());
        let home = || var("HOME").map(|h| h.join(".cache"));
        let dir = var("XDG_CACHE_HOME").or_else(home).or_else(|| var("LOCALAPPDATA"))?;
        let all = corlib().iter().flat_map(|t| t.name.bytes().chain(t.src.bytes()));
        let hash = all.fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
        Some(dir.join("newbf").join(format!("corlib-{hash:016x}")))
    })
    .clone()
}

/// Where the corlib's file `i` is.
pub fn path(i: usize) -> Option<PathBuf> {
    let t = corlib().get(i)?;
    if let Some(p) = given().map(|d| d.join(&t.name))
        && p.is_file()
    {
        return Some(p);
    }
    let path = cache()?.join(&t.name);
    if !path.is_file() {
        let dir = path.parent()?;
        std::fs::create_dir_all(dir).ok()?;
        // (Two servers may write it at once.)
        let new = dir.join(format!(".{}-{}", i, std::process::id()));
        std::fs::write(&new, &t.src).ok()?;
        if let Ok(m) = std::fs::metadata(&new) {
            let mut p = m.permissions();
            p.set_readonly(true);
            let _ = std::fs::set_permissions(&new, p);
        }
        std::fs::rename(&new, &path).ok()?;
    }
    Some(path)
}

/// Which of the corlib's files is at the path `name`.
pub fn file(name: &str) -> Option<usize> {
    let path = Path::new(name);
    let dirs = [given(), cache()];
    let within = |d: &PathBuf| path.strip_prefix(d).or_else(|_| path.strip_prefix(crate::store::real(d))).ok().map(Path::to_path_buf);
    let rest = dirs.iter().flatten().find_map(within)?;
    corlib().iter().position(|t| Path::new(&t.name) == rest)
}
