//! N15: the scoped type resolver.
//!
//! Every type declaration (class, struct, interface, enum) has a *full name*:
//! its enclosing types' names and its own, joined by `.` (namespaces are not
//! part of it, as in the symbol prefixes `lower_type` builds). A type is
//! *registered* (in `StructTable::by_name`, `enums`, …, and as `defs[id].name`)
//! under its simple name, unless that simple name is declared more than once
//! (a *clash*): then a nested type registers under its full name, and only
//! the first top-level one keeps the simple name.
//!
//! A clashing simple name is resolved from the current type scope outward, as
//! upstream does: the scope type's nested types, then those of its bases
//! (except `private` ones), then the enclosing type's, and so on, then the
//! top level. The scope is a thread-local stack that each pass pushes as it
//! walks into a type ([`enter_decl`]); [`rn`] maps a name to the registered
//! name it denotes there. A name that does not clash resolves as before.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use newbf_parser::{Item, Member, Modifier, Type as AstType, TypeDecl, TypeKind};

struct TypeInfo {
    /// The name the type is registered under.
    reg: String,
    /// The first segment of each base type, as written.
    bases: Vec<Vec<String>>,
    private: bool,
}

#[derive(Default)]
struct Scopes {
    /// Full name → info.
    types: HashMap<String, TypeInfo>,
    /// A declaration's name span `(file, lo)` → its full name (for an
    /// extension, the full name of the type it extends).
    decls: HashMap<(u32, u32), String>,
    /// Simple names declared more than once.
    clash: HashSet<String>,
}

thread_local! {
    static SCOPES: RefCell<Scopes> = RefCell::new(Scopes::default());
    static STACK: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn parent(full: &str) -> Option<&str> {
    full.rfind('.').map(|i| &full[..i])
}

fn path_names(ty: &AstType, src: &str) -> Option<Vec<String>> {
    match ty {
        AstType::Path { segments, .. } => {
            Some(segments.iter().map(|s| s.name.text(src).to_string()).collect())
        }
        _ => None,
    }
}

impl Scopes {
    fn collect(&mut self, items: &[Item], prefix: &str, src: &str, counts: &mut HashMap<String, u32>, tops: &mut Vec<String>) {
        for item in items {
            match item {
                Item::Namespace { body: Some(body), .. } => self.collect(body, prefix, src, counts, tops),
                Item::Type(td) => self.collect_type(td, prefix, src, counts, tops),
                _ => {}
            }
        }
    }

    fn collect_type(&mut self, td: &TypeDecl, prefix: &str, src: &str, counts: &mut HashMap<String, u32>, tops: &mut Vec<String>) {
        let simple = td.name.text(src).to_string();
        let full = if prefix.is_empty() { simple.clone() } else { format!("{prefix}.{simple}") };
        if td.kind != TypeKind::Extension && !self.types.contains_key(&full) {
            if td.generic_params.is_empty() {
                *counts.entry(simple.clone()).or_insert(0) += 1;
            }
            if prefix.is_empty() {
                tops.push(full.clone());
            }
            let private = td.modifiers.iter().any(|(m, _)| *m == Modifier::Private);
            let bases = td.bases.iter().filter_map(|b| path_names(b, src)).collect();
            self.types.insert(full.clone(), TypeInfo { reg: simple.clone(), bases, private });
            self.decls.insert((td.name.file.0, td.name.lo), full.clone());
        }
        for m in &td.members {
            if let Member::Nested(n) = m {
                self.collect_type(n, &full, src, counts, tops);
            }
        }
    }

    /// The extensions' targets, resolved once every type is known.
    fn collect_ext(&mut self, items: &[Item], prefix: &str, src: &str) {
        for item in items {
            match item {
                Item::Namespace { body: Some(body), .. } => self.collect_ext(body, prefix, src),
                Item::Type(td) => self.collect_ext_type(td, prefix, src),
                _ => {}
            }
        }
    }

    fn collect_ext_type(&mut self, td: &TypeDecl, prefix: &str, src: &str) {
        let simple = td.name.text(src);
        let key = (td.name.file.0, td.name.lo);
        if td.kind == TypeKind::Extension {
            let target = if prefix.is_empty() {
                self.types.contains_key(simple).then(|| simple.to_string())
            } else {
                self.lookup(prefix, simple, 0)
            };
            if let Some(t) = target {
                self.decls.insert(key, t);
            }
        }
        let full = self.decls.get(&key).cloned().unwrap_or_else(|| {
            if prefix.is_empty() { simple.to_string() } else { format!("{prefix}.{simple}") }
        });
        for m in &td.members {
            if let Member::Nested(n) = m {
                self.collect_ext_type(n, &full, src);
            }
        }
    }

    /// The full name `name` denotes inside the type `scope`.
    fn lookup(&self, scope: &str, name: &str, depth: u32) -> Option<String> {
        let mut cur = Some(scope);
        while let Some(c) = cur {
            if let Some(f) = self.member(c, name, true, depth) {
                return Some(f);
            }
            cur = parent(c);
        }
        self.types.contains_key(name).then(|| name.to_string())
    }

    /// A dotted path (`A.B.C`) from `scope` (`None` = the top level).
    fn lookup_path(&self, scope: Option<&str>, path: &[String], depth: u32) -> Option<String> {
        let (first, rest) = path.split_first()?;
        let mut f = match scope {
            Some(s) => self.lookup(s, first, depth)?,
            None => self.types.contains_key(first.as_str()).then(|| first.clone())?,
        };
        for seg in rest {
            f = self.member(&f, seg, false, depth)?;
        }
        Some(f)
    }

    /// A type nested in `owner` or (non-private) in one of its bases.
    fn member(&self, owner: &str, name: &str, allow_private: bool, depth: u32) -> Option<String> {
        let cand = format!("{owner}.{name}");
        if let Some(i) = self.types.get(&cand)
            && (allow_private || !i.private)
        {
            return Some(cand);
        }
        if depth > 8 {
            return None;
        }
        let info = self.types.get(owner)?;
        for b in &info.bases {
            let bf = self.lookup_path(parent(owner), b, depth + 1);
            if let Some(bf) = bf
                && bf != owner
                && let Some(r) = self.member(&bf, name, false, depth + 1)
            {
                return Some(r);
            }
        }
        None
    }
}

/// Index every type declaration of the program (called at the start of each
/// `StructTable::build`).
pub(crate) fn build<'a>(files: impl Iterator<Item = (&'a [Item], &'a str)> + Clone) {
    let mut s = Scopes::default();
    let mut counts = HashMap::new();
    let mut tops = Vec::new();
    for (items, src) in files.clone() {
        s.collect(items, "", src, &mut counts, &mut tops);
    }
    s.clash = counts.into_iter().filter(|(_, n)| *n > 1).map(|(k, _)| k).collect();
    let mut top_seen: HashSet<String> = HashSet::new();
    for top in tops {
        top_seen.insert(top);
    }
    for (full, info) in s.types.iter_mut() {
        if s.clash.contains(&info.reg) && !top_seen.contains(full.as_str()) {
            info.reg = full.clone();
        }
    }
    for (items, src) in files {
        s.collect_ext(items, "", src);
    }
    SCOPES.with(|c| *c.borrow_mut() = s);
    STACK.with(|c| c.borrow_mut().clear());
}

/// The full name of a declaration (an extension's target's), if indexed.
pub(crate) fn full_of(td: &TypeDecl) -> Option<String> {
    SCOPES.with(|c| c.borrow().decls.get(&(td.name.file.0, td.name.lo)).cloned())
}

/// The name `td` is registered under (its simple name unless that clashes).
pub(crate) fn reg_name(td: &TypeDecl, src: &str) -> String {
    SCOPES.with(|c| {
        let s = c.borrow();
        s.decls
            .get(&(td.name.file.0, td.name.lo))
            .and_then(|f| s.types.get(f))
            .map(|i| i.reg.clone())
            .unwrap_or_else(|| td.name.text(src).to_string())
    })
}

/// The registered name a type name written in the current scope denotes.
pub(crate) fn rn(name: &str) -> Cow<'_, str> {
    SCOPES.with(|c| {
        let s = c.borrow();
        if !s.clash.contains(name) {
            return Cow::Borrowed(name);
        }
        let scope = STACK.with(|st| st.borrow().last().cloned());
        let full = match scope {
            Some(sc) => s.lookup(&sc, name, 0),
            None => s.types.contains_key(name).then(|| name.to_string()),
        };
        match full.and_then(|f| s.types.get(&f)) {
            Some(i) if i.reg != name => Cow::Owned(i.reg.clone()),
            _ => Cow::Borrowed(name),
        }
    })
}

/// Whether `name` is a simple name declared more than once.
pub(crate) fn clashes(name: &str) -> bool {
    SCOPES.with(|c| c.borrow().clash.contains(name))
}

/// Pops the scope pushed by [`enter_decl`] / [`enter`] when dropped.
pub(crate) struct ScopeGuard(bool);

impl Drop for ScopeGuard {
    fn drop(&mut self) {
        if self.0 {
            STACK.with(|c| {
                c.borrow_mut().pop();
            });
        }
    }
}

/// Enter the scope of type declaration `td` (no-op when it is not indexed).
pub(crate) fn enter_decl(td: &TypeDecl) -> ScopeGuard {
    match full_of(td) {
        Some(f) => enter(f),
        None => ScopeGuard(false),
    }
}

/// Enter the scope of the type with full name `full`.
pub(crate) fn enter(full: String) -> ScopeGuard {
    STACK.with(|c| c.borrow_mut().push(full));
    ScopeGuard(true)
}

/// A name map whose `get`/`contains_key` resolve a type name through [`rn`]
/// (everything else derefs to the `HashMap`). Use `raw` for a registered name.
#[derive(Debug, Clone)]
pub(crate) struct NameMap<V>(pub HashMap<String, V>);

impl<V> Default for NameMap<V> {
    fn default() -> Self {
        NameMap(HashMap::new())
    }
}

impl<V> NameMap<V> {
    pub(crate) fn get(&self, k: &str) -> Option<&V> {
        self.0.get(&*rn(k))
    }
    pub(crate) fn contains_key(&self, k: &str) -> bool {
        self.get(k).is_some()
    }
    pub(crate) fn raw(&self, k: &str) -> Option<&V> {
        self.0.get(k)
    }
}

impl<V> std::ops::Deref for NameMap<V> {
    type Target = HashMap<String, V>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<V> std::ops::DerefMut for NameMap<V> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

/// The registered name of a dotted type path `A.B.C` written in the current
/// scope (`None` when it names no indexed type).
pub(crate) fn rn_path(segs: &[String]) -> Option<String> {
    SCOPES.with(|c| {
        let s = c.borrow();
        let scope = STACK.with(|st| st.borrow().last().cloned());
        let full = s.lookup_path(scope.as_deref(), segs, 0)?;
        s.types.get(&full).map(|i| i.reg.clone())
    })
}

/// The identifiers of a member-access chain `A.B.C` (`None` for anything else).
pub(crate) fn expr_path(e: &newbf_parser::Expr, src: &str) -> Option<Vec<String>> {
    match e {
        newbf_parser::Expr::Ident(s) => Some(vec![s.text(src).to_string()]),
        newbf_parser::Expr::Member { base, name, conditional: false, .. } => {
            let mut p = expr_path(base, src)?;
            p.push(name.text(src).to_string());
            Some(p)
        }
        _ => None,
    }
}
