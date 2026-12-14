//! N15: the scoped type resolver.
//!
//! Every type declaration (class, struct, interface, enum) has a *full name*:
//! its namespace, its enclosing types' names and its own, joined by `.`
//! (N21: namespaces are part of it). A type is *registered* (in
//! `StructTable::by_name`, `enums`, …, and as `defs[id].name`) under its
//! simple name, unless that simple name is declared more than once (a
//! *clash*): then a nested type registers under its full name, and of the
//! top-level ones only the *primary* (one in no namespace, else the first
//! declared) keeps the simple name; the others register under their full
//! names (`NsB.Foo`), which are also their symbol prefixes.
//!
//! A clashing simple name is resolved from the current type scope outward, as
//! upstream does: the scope type's nested types, then those of its bases
//! (except `private` ones), then the enclosing type's, and so on, then the
//! top level. The scope is a thread-local stack that each pass pushes as it
//! walks into a type ([`enter_decl`]); [`rn`] maps a name to the registered
//! name it denotes there. A name that does not clash resolves as before.

use std::borrow::Cow;
use std::cell::RefCell;
use crate::fxmap::{HashMap, HashSet};

use newbf_parser::{Item, Member, Modifier, Type as AstType, TypeDecl, TypeKind};

struct TypeInfo {
    /// The name the type is registered under.
    reg: String,
    /// The first segment of each base type, as written.
    bases: Vec<Vec<String>>,
    private: bool,
    /// N21: the declaring file and namespace (`""` for none).
    file: u32,
    ns: String,
}

#[derive(Default)]
struct Scopes {
    /// Full name → info.
    types: HashMap<String, TypeInfo>,
    /// A declaration's name span `(file, lo)` → its full name (for an
    /// extension, the full name of the type it extends).
    decls: HashMap<(u32, u32), String>,
    /// N40: the names of type parameters.
    params: HashSet<String>,
    /// Simple names declared more than once.
    clash: HashSet<String>,
    /// N21: simple name → full name of the top-level type registered under it.
    primary: HashMap<String, String>,
    /// N21: `using Ns;` directives: (file, enclosing namespace, `Ns`).
    usings: Vec<(u32, String, String)>,
}

thread_local! {
    static SCOPES: RefCell<Scopes> = RefCell::new(Scopes::default());
    static STACK: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    /// N40: the type parameters of the code being lowered, innermost last.
    static PARAMS: RefCell<Vec<Vec<String>>> = const { RefCell::new(Vec::new()) };
    /// N40: the type each generic method is declared in, by the file and the
    /// place of its name: an instance is made far from its declaration.
    static MEMBERS: RefCell<HashMap<(u32, u32), String>> = RefCell::new(HashMap::default());
    /// N40: and that of each lambda and local function, by its symbol.
    static BODIES: RefCell<HashMap<String, String>> = RefCell::new(HashMap::default());
}

/// The lambda or local function `sym` is written in the current scope.
pub(crate) fn note_body(sym: &str) {
    if let Some(full) = current() {
        BODIES.with(|m| m.borrow_mut().insert(sym.to_string(), full));
    }
}

/// Enter the scope of a function [`note_body`] was told of.
pub(crate) fn enter_body(sym: &str) -> ScopeGuard {
    BODIES.with(|m| m.borrow().get(sym).cloned()).map_or(ScopeGuard(false), enter)
}

/// The generic method named at `name` is declared in the current scope.
pub(crate) fn note_member(name: newbf_lexer::Span) {
    if let Some(full) = current() {
        MEMBERS.with(|m| m.borrow_mut().insert((name.file.0, name.lo), full));
    }
}

/// Enter the scope of a method [`note_member`] was told of.
pub(crate) fn enter_member(name: newbf_lexer::Span) -> ScopeGuard {
    match MEMBERS.with(|m| m.borrow().get(&(name.file.0, name.lo)).cloned()) {
        Some(f) => enter(f),
        None => ScopeGuard(false),
    }
}

fn join_ns(a: &str, b: &str) -> String {
    if a.is_empty() { b.to_string() } else if b.is_empty() { a.to_string() } else { format!("{a}.{b}") }
}

/// A namespace path as written (`A.B`), without spaces. NewBF's corlib is
/// declared in the root namespace, where upstream's is in `System.*`; so
/// `System` and its sub-namespaces are the root namespace here.
fn ns_text(ty: &AstType, src: &str) -> String {
    let t: String = ty.span().text(src).chars().filter(|c| !c.is_whitespace()).collect();
    if t == "System" || t.starts_with("System.") { String::new() } else { t }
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
    fn collect(&mut self, items: &[Item], ns: &str, src: &str, counts: &mut HashMap<String, u32>, tops: &mut Vec<String>) {
        // `namespace X;` (no body) puts the rest of the file in `X`.
        let mut ns = ns.to_string();
        for item in items {
            match item {
                Item::Namespace { path, body: Some(body), .. } => {
                    let inner = join_ns(&ns, &ns_text(path, src));
                    self.collect(body, &inner, src, counts, tops)
                }
                Item::Namespace { path, body: None, .. } => ns = join_ns(&ns, &ns_text(path, src)),
                Item::Using { is_static: false, alias: None, target, span, .. } => {
                    self.usings.push((span.file.0, ns.clone(), ns_text(target, src)));
                }
                Item::Type(td) => self.collect_type(td, &ns, &ns, src, counts, tops),
                Item::Delegate { name, generic_params, owner, .. } if generic_params.is_empty() => {
                    let of = owner.iter().fold(ns.clone(), |p, o| join_ns(&p, o.text(src)));
                    self.collect_fn_type(*name, &of, &ns, src, counts, tops);
                }
                Item::TypeAlias { name, generic_params, target: AstType::Function { .. }, .. } if generic_params.is_empty() => {
                    self.collect_fn_type(*name, &ns, &ns, src, counts, tops);
                }
                _ => {}
            }
        }
    }

    /// N40: a named delegate or function type has a scope and a registered
    /// name as a class has.
    fn collect_fn_type(&mut self, name: newbf_lexer::Span, prefix: &str, ns: &str, src: &str, counts: &mut HashMap<String, u32>, tops: &mut Vec<String>) {
        let simple = name.text(src).to_string();
        let full = join_ns(prefix, &simple);
        if self.types.contains_key(&full) {
            return;
        }
        *counts.entry(simple.clone()).or_insert(0) += 1;
        if prefix == ns {
            tops.push(full.clone());
        }
        self.types.insert(
            full.clone(),
            TypeInfo { reg: simple, bases: Vec::new(), private: false, file: name.file.0, ns: ns.to_string() },
        );
        self.decls.insert((name.file.0, name.lo), full);
    }

    fn collect_type(&mut self, td: &TypeDecl, prefix: &str, ns: &str, src: &str, counts: &mut HashMap<String, u32>, tops: &mut Vec<String>) {
        let simple = td.name.text(src).to_string();
        let full = join_ns(prefix, &simple);
        self.params.extend(td.generic_params.iter().map(|g| g.name.text(src).to_string()));
        if td.kind != TypeKind::Extension && !self.types.contains_key(&full) {
            if td.generic_params.is_empty() {
                *counts.entry(simple.clone()).or_insert(0) += 1;
            }
            if prefix == ns {
                tops.push(full.clone());
            }
            let private = td.modifiers.iter().any(|(m, _)| *m == Modifier::Private);
            let bases = td.bases.iter().filter_map(|b| path_names(b, src)).collect();
            self.types.insert(
                full.clone(),
                TypeInfo { reg: simple.clone(), bases, private, file: td.name.file.0, ns: ns.to_string() },
            );
            self.decls.insert((td.name.file.0, td.name.lo), full.clone());
        } else if td.kind != TypeKind::Extension && !td.generic_params.is_empty() {
            // N35: `class C<T>` beside `class C`: the same scope.
            self.decls.insert((td.name.file.0, td.name.lo), full.clone());
        }
        for m in &td.members {
            match m {
                Member::Nested(n) => self.collect_type(n, &full, ns, src, counts, tops),
                Member::Method {
                    return_ty: AstType::Function { params, span, .. },
                    name,
                    generic_params,
                    body: newbf_parser::MethodBody::None,
                    ..
                } if generic_params.is_empty()
                    && td.generic_params.is_empty()
                    && params.is_empty()
                    && !span.text(src).contains('(') =>
                {
                    self.collect_fn_type(*name, &full, ns, src, counts, tops);
                }
                Member::Method { generic_params, .. } => {
                    self.params.extend(generic_params.iter().map(|g| g.name.text(src).to_string()));
                }
                _ => {}
            }
        }
    }

    /// The extensions' targets, resolved once every type is known.
    fn collect_ext(&mut self, items: &[Item], ns: &str, src: &str) {
        let mut ns = ns.to_string();
        for item in items {
            match item {
                Item::Namespace { path, body: Some(body), .. } => {
                    let inner = join_ns(&ns, &ns_text(path, src));
                    self.collect_ext(body, &inner, src)
                }
                Item::Namespace { path, body: None, .. } => ns = join_ns(&ns, &ns_text(path, src)),
                Item::Type(td) => self.collect_ext_type(td, &ns, src),
                _ => {}
            }
        }
    }

    fn collect_ext_type(&mut self, td: &TypeDecl, prefix: &str, src: &str) {
        let simple = td.name.text(src);
        let key = (td.name.file.0, td.name.lo);
        if td.kind == TypeKind::Extension {
            // N28: a dotted name (`extension Outer.Inner`) walks the members.
            let mut segs = simple.split('.');
            let first = segs.next().unwrap_or("");
            let mut target = self.lookup(prefix, first, 0);
            for seg in segs {
                target = target.and_then(|t| self.member(&t, seg, true, 0));
            }
            // N29: `extension Ns.{` (a namespace's `static { }` block, the
            // unit comptime emission into it makes).
            if target.is_none() && simple.contains('.') {
                let path: Vec<String> = simple.split('.').map(str::to_string).collect();
                target = self.lookup_path((!prefix.is_empty()).then_some(prefix), &path, 0);
            }
            if let Some(t) = target {
                self.decls.insert(key, t);
            }
        }
        let full = self.decls.get(&key).cloned().unwrap_or_else(|| join_ns(prefix, simple));
        for m in &td.members {
            if let Member::Nested(n) = m {
                self.collect_ext_type(n, &full, src);
            }
        }
    }

    /// The full name `name` denotes inside the type `scope`.
    /// `scope` is a type's full name or a namespace (`""`: the top level).
    /// The scope's types and their bases, then each enclosing namespace, then
    /// the `using`s in force there, then the top level.
    fn lookup(&self, scope: &str, name: &str, depth: u32) -> Option<String> {
        let mut cur = (!scope.is_empty()).then_some(scope);
        while let Some(c) = cur {
            if let Some(f) = self.member(c, name, true, depth) {
                return Some(f);
            }
            cur = parent(c);
        }
        if let Some(f) = self.via_usings(scope, name) {
            return Some(f);
        }
        self.global(name)
    }

    /// A top-level name: a type in no namespace, else the primary one.
    fn global(&self, name: &str) -> Option<String> {
        if self.types.contains_key(name) {
            return Some(name.to_string());
        }
        self.primary.get(name).cloned()
    }

    /// N21: `name` through the `using` directives in force in `scope`: those of
    /// the scope's file whose namespace block encloses the scope.
    fn via_usings(&self, scope: &str, name: &str) -> Option<String> {
        if self.usings.is_empty() {
            return None;
        }
        // The outermost type of the scope carries its file and namespace.
        let mut info = None;
        let mut cur = Some(scope);
        while let Some(c) = cur {
            if let Some(i) = self.types.get(c) {
                info = Some(i);
            }
            cur = parent(c);
        }
        let i = info?;
        self.usings
            .iter()
            .filter(|(f, ns, _)| *f == i.file && (ns.is_empty() || i.ns == *ns || i.ns.starts_with(&format!("{ns}."))))
            .find_map(|(_, _, target)| {
                let cand = join_ns(target, name);
                self.types.contains_key(&cand).then_some(cand)
            })
    }

    /// A dotted path (`A.B.C`) from `scope` (`None` = the top level). N21: the
    /// leading segments may name a namespace (`NsA.Foo`, or relative to an
    /// enclosing namespace).
    fn lookup_path(&self, scope: Option<&str>, path: &[String], depth: u32) -> Option<String> {
        let (first, rest) = path.split_first()?;
        let start = match scope {
            Some(s) => self.lookup(s, first, depth),
            None => self.global(first),
        };
        // N40: a type of some other namespace that only its simple name finds
        // gives way to a namespace of that name.
        if let Some(f) = start
            && let Some(f) = rest.iter().try_fold(f, |f, seg| self.member(&f, seg, false, depth))
        {
            return Some(f);
        }
        // `Ns.Sub.Type…`: the longest namespace-qualified prefix that is a
        // type, tried from each enclosing namespace outward.
        let mut bases: Vec<String> = Vec::new();
        let mut cur = scope.filter(|s| !s.is_empty());
        while let Some(c) = cur {
            if !self.types.contains_key(c) {
                bases.push(c.to_string());
            }
            cur = parent(c);
        }
        bases.push(String::new());
        let (f, rest) = bases.iter().find_map(|b| {
            (2..=path.len()).rev().find_map(|i| {
                let cand = join_ns(b, &path[..i].join("."));
                self.types.contains_key(&cand).then(|| (cand, &path[i..]))
            })
        })?;
        rest.iter().try_fold(f, |f, seg| self.member(&f, seg, false, depth))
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
    MEMBERS.with(|m| m.borrow_mut().clear());
    BODIES.with(|m| m.borrow_mut().clear());
    let mut s = Scopes::default();
    let mut counts = HashMap::default();
    let mut tops = Vec::new();
    for (items, src) in files.clone() {
        s.collect(items, "", src, &mut counts, &mut tops);
    }
    let is_param = |g: &String| counts.contains_key(g);
    let shadowed: Vec<String> = s.params.iter().filter(|g| is_param(g)).cloned().collect();
    s.clash = counts.into_iter().filter(|(_, n)| *n > 1).map(|(k, _)| k).collect();
    // The primary top-level type of each simple name: one in no namespace,
    // else the first declared.
    for top in &tops {
        let Some(info) = s.types.get(top) else { continue };
        let simple = info.reg.clone();
        let replace = match s.primary.get(&simple) {
            None => true,
            Some(cur) => !s.types.get(cur).is_some_and(|c| c.ns.is_empty()) && info.ns.is_empty(),
        };
        if replace {
            s.primary.insert(simple, top.clone());
        }
    }
    let hidden: HashSet<String> = shadowed.iter().filter(|g| !s.clash.contains(*g)).cloned().collect();
    let primaries: HashSet<String> = s.primary.values().cloned().collect();
    // A clashing top-level type that is not primary registers under its full
    // (namespace-qualified) name; a clashing nested type under its top-level
    // type's registered name plus its path (`Outer.Inner`, `NsB.Outer.Inner`),
    // which is also its symbol prefix.
    let mut tops_reg: HashMap<String, String> = HashMap::default();
    for (full, info) in s.types.iter_mut() {
        let path = if info.ns.is_empty() { full.as_str() } else { full.get(info.ns.len() + 1..).unwrap_or("") };
        if !path.contains('.') {
            if s.clash.contains(&info.reg) && !primaries.contains(full.as_str()) {
                info.reg = full.clone();
            }
            tops_reg.insert(full.clone(), info.reg.clone());
        }
    }
    for (full, info) in s.types.iter_mut() {
        let path = if info.ns.is_empty() { full.as_str() } else { full.get(info.ns.len() + 1..).unwrap_or("") };
        if let Some((top, rest)) = path.split_once('.')
            && s.clash.contains(&info.reg)
        {
            let top_reg = tops_reg.get(&join_ns(&info.ns, top)).cloned().unwrap_or_else(|| top.to_string());
            info.reg = format!("{top_reg}.{rest}");
        }
    }
    for (items, src) in files {
        s.collect_ext(items, "", src);
    }
    // (A name a type parameter hides is looked up, not taken as it is; it
    // still registers under its simple name.)
    s.clash.extend(hidden);
    SCOPES.with(|c| *c.borrow_mut() = s);
    STACK.with(|c| c.borrow_mut().clear());
    PARAMS.with(|c| c.borrow_mut().clear());
}

/// The full name of a declaration (an extension's target's), if indexed.
pub(crate) fn full_of(td: &TypeDecl) -> Option<String> {
    SCOPES.with(|c| c.borrow().decls.get(&(td.name.file.0, td.name.lo)).cloned())
}

/// N30: the full (namespace-qualified) name of the type registered as
/// `reg`, when exactly one type is.
pub(crate) fn full_by_reg(reg: &str, owner: Option<&str>) -> Option<String> {
    SCOPES.with(|c| {
        let s = c.borrow();
        // A name written in the current scope (else in `owner`, a registered
        // name): the type it denotes.
        let scope = STACK.with(|st| st.borrow().last().cloned()).or_else(|| {
            let o = owner?;
            s.types.iter().find(|(_, i)| i.reg == o).map(|(f, _)| f.clone())
        });
        if let Some(f) = match scope {
            Some(sc) => s.lookup(&sc, reg, 0),
            None => s.global(reg),
        } {
            return Some(f);
        }
        let mut it = s.types.iter().filter(|(_, i)| i.reg == reg).map(|(f, _)| f.clone());
        let first = it.next()?;
        it.next().is_none().then_some(first)
    })
}

/// N31: whether the type whose full name is `full` is declared in a corlib
/// (prelude) file: those keep no namespace in NewBF, where upstream's are in
/// `System` (or `System.Collections`).
pub(crate) fn declared_in_corlib(full: &str) -> bool {
    let n = newbf_corlib::prelude().len() as u32;
    SCOPES.with(|c| {
        c.borrow().decls.iter().any(|((file, _), f)| {
            f == full && ((10_000..10_000 + n).contains(file) || (50_000..50_000 + n).contains(file))
        })
    })
}

/// The name `td` is registered under (its simple name unless that clashes).
pub(crate) fn reg_name(td: &TypeDecl, src: &str) -> String {
    reg_at(td.name, src)
}

/// The name the type or delegate whose name is at `name` is registered under.
pub(crate) fn reg_at(name: newbf_lexer::Span, src: &str) -> String {
    SCOPES.with(|c| {
        let s = c.borrow();
        s.decls
            .get(&(name.file.0, name.lo))
            .and_then(|f| s.types.get(f))
            .map(|i| i.reg.clone())
            .unwrap_or_else(|| name.text(src).to_string())
    })
}

/// Enter the scope that the type or delegate whose name is at `name` is in.
pub(crate) fn enter_around(name: newbf_lexer::Span) -> ScopeGuard {
    let full = SCOPES.with(|c| c.borrow().decls.get(&(name.file.0, name.lo)).cloned());
    full.and_then(|f| parent(&f).map(str::to_string)).map_or(ScopeGuard(false), enter)
}

/// The registered name that a type written `A.B` denotes here.
pub(crate) fn rn_ty(ty: &AstType, src: &str) -> Option<String> {
    let names = path_names(ty, src)?;
    if let [one] = &names[..] {
        return Some(rn(one).into_owned());
    }
    rn_path(&names).or_else(|| names.last().cloned())
}

/// The registered name a type name written in the current scope denotes.
pub(crate) fn rn(name: &str) -> Cow<'_, str> {
    SCOPES.with(|c| {
        let s = c.borrow();
        // N29: `Self` is the type whose scope we are in.
        if name == "Self"
            && let Some(top) = STACK.with(|st| st.borrow().last().cloned())
            && let Some(i) = s.types.get(&top)
        {
            return Cow::Owned(i.reg.clone());
        }
        if !s.clash.contains(name) {
            return Cow::Borrowed(name);
        }
        // N40: inside `M<V>` a `V` is the parameter, whatever `V` is outside.
        if PARAMS.with(|p| p.borrow().last().is_some_and(|p| p.iter().any(|g| g == name))) {
            return Cow::Borrowed("\0");
        }
        let scope = STACK.with(|st| st.borrow().last().cloned());
        let full = match scope {
            Some(sc) => s.lookup(&sc, name, 0),
            None => s.global(name),
        };
        match full.and_then(|f| s.types.get(&f)) {
            Some(i) if i.reg != name => Cow::Owned(i.reg.clone()),
            _ => Cow::Borrowed(name),
        }
    })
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

/// N40: `names` are type parameters until this is dropped.
pub(crate) struct ParamsGuard;

impl Drop for ParamsGuard {
    fn drop(&mut self) {
        PARAMS.with(|p| p.borrow_mut().pop());
    }
}

pub(crate) fn enter_params(names: Vec<String>) -> ParamsGuard {
    PARAMS.with(|p| p.borrow_mut().push(names));
    ParamsGuard
}

/// The full name of the type whose scope is the current one.
pub(crate) fn current() -> Option<String> {
    STACK.with(|c| c.borrow().last().cloned())
}

/// Enter the scope of the type with full name `full`.
pub(crate) fn enter(full: String) -> ScopeGuard {
    STACK.with(|c| c.borrow_mut().push(full));
    ScopeGuard(true)
}

/// Enter the scope of the type registered as `reg`.
pub(crate) fn enter_reg(reg: &str) -> ScopeGuard {
    let full = SCOPES.with(|c| c.borrow().types.iter().find(|(_, i)| i.reg == reg).map(|(f, _)| f.clone()));
    full.map_or(ScopeGuard(false), enter)
}

/// A name map whose `get`/`contains_key` resolve a type name through [`rn`]
/// (everything else derefs to the `HashMap`). Use `raw` for a registered name.
#[derive(Debug, Clone)]
pub(crate) struct NameMap<V>(pub HashMap<String, V>);

impl<V> Default for NameMap<V> {
    fn default() -> Self {
        NameMap(HashMap::default())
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
        // N29: `Self.X` starts at the type whose scope we are in.
        let full = match (segs, scope.as_deref()) {
            ([first, rest @ ..], Some(top)) if first == "Self" && s.types.contains_key(top) => {
                if rest.is_empty() {
                    top.to_string()
                } else {
                    let mut p = vec![top.to_string()];
                    p.extend(rest.iter().cloned());
                    s.lookup_path(None, &p, 0)?
                }
            }
            _ => s.lookup_path(scope.as_deref(), segs, 0)?,
        };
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
