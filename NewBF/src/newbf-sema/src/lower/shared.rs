//! N46: the methods that several projects add to one type, where only the types
//! of an instance tell which of them a name means (check/shared.rs, SEEN_MARK):
//! those of the projects that the code sees, and that its type arguments' own
//! projects see.

use std::cell::Cell;

use newbf_ir::{IrType, PROJECT_MARK, SEEN_MARK, StructId};
use newbf_parser::{Item, Member, TypeDecl};

use super::{MethodSig, SourceFile, StructTable, TyEnv, names};
use crate::fxmap::HashMap;
use crate::projects::{project_of, seen_by, sees};

thread_local! {
    /// Whether the program has such a name.
    static ANY: Cell<bool> = const { Cell::new(false) };
    /// What the type arguments of the instance being lowered see.
    static NOW: Cell<u64> = const { Cell::new(0) };
}

/// The methods of a type by name.
#[derive(Default, Clone)]
pub(super) struct MethodMap {
    all: HashMap<String, Vec<MethodSig>>,
    /// Those of a name that several projects declare, for each set of the
    /// projects that declare it.
    seen: Vec<(String, u64, Vec<MethodSig>)>,
}

impl std::ops::Deref for MethodMap {
    type Target = HashMap<String, Vec<MethodSig>>;
    fn deref(&self) -> &Self::Target {
        &self.all
    }
}

impl std::ops::DerefMut for MethodMap {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.all
    }
}

impl<'a> IntoIterator for &'a MethodMap {
    type Item = (&'a String, &'a Vec<MethodSig>);
    type IntoIter = std::collections::hash_map::Iter<'a, String, Vec<MethodSig>>;
    fn into_iter(self) -> Self::IntoIter {
        self.all.iter()
    }
}

impl MethodMap {
    pub(super) fn get(&self, name: &str) -> Option<&Vec<MethodSig>> {
        let Some((base, from)) = split(name) else { return self.all.get(name) };
        let now = seen_by(from) | NOW.get();
        let mut mine = self.seen.iter().filter(|s| s.0 == base).peekable();
        if mine.peek().is_none() {
            return self.all.get(base);
        }
        // (The sets go from the smallest: the last that is seen whole.)
        mine.filter(|s| s.1 & !now == 0).last().map(|s| &s.2)
    }

    pub(super) fn contains_key(&self, name: &str) -> bool {
        self.get(name).is_some()
    }
}

fn split(name: &str) -> Option<(&str, u16)> {
    if !ANY.get() {
        return None;
    }
    let (base, from) = name.rsplit_once(SEEN_MARK)?;
    Some((base, from.parse().ok()?))
}

/// Gather the methods that projects declare beside one another.
pub(super) fn gather(t: &mut StructTable, all: &[SourceFile<'_>]) {
    let any = crate::projects::several() && all.iter().any(|f| f.src.contains(SEEN_MARK));
    ANY.set(any);
    NOW.set(0);
    t.projects.clear();
    if !any {
        return;
    }
    for f in all {
        projects_of(&f.unit.items, f.src, t);
    }
    for m in &mut t.methods {
        let mut by_name: HashMap<String, Vec<(u16, Vec<MethodSig>)>> = HashMap::default();
        for (k, sigs) in &m.all {
            if let Some((base, p)) = k.rsplit_once(PROJECT_MARK)
                && let Ok(p) = p.parse()
            {
                by_name.entry(base.to_string()).or_default().push((p, sigs.clone()));
            }
        }
        for (name, mut marked) in by_name {
            marked.sort_by_key(|x| x.0);
            let plain = m.all.get(&name).cloned().unwrap_or_default();
            for set in 0u32..1 << marked.len().min(10) {
                let (mut bits, mut sigs) = (0u64, plain.clone());
                let mut theirs: Vec<u16> = vec![0; sigs.len()];
                for (_, (p, more)) in marked.iter().enumerate().filter(|(i, _)| set >> i & 1 == 1) {
                    bits |= 1 << p;
                    for s in more {
                        match sigs.iter().position(|o| o.params == s.params && o.elems == s.elems) {
                            Some(i) if theirs[i] == 0 || sees(*p, theirs[i]) => {
                                sigs[i] = s.clone();
                                theirs[i] = *p;
                            }
                            Some(_) => {}
                            None => {
                                sigs.push(s.clone());
                                theirs.push(*p);
                            }
                        }
                    }
                }
                m.seen.push((name.clone(), bits, sigs));
            }
        }
        m.seen.sort_by_key(|s| s.1.count_ones());
    }
}

fn projects_of(items: &[Item], src: &str, t: &mut StructTable) {
    for i in items {
        match i {
            Item::Namespace { body: Some(b), .. } => projects_of(b, src, t),
            Item::Type(td) => type_project(td, src, t),
            _ => {}
        }
    }
}

fn type_project(td: &TypeDecl, src: &str, t: &mut StructTable) {
    if td.kind != newbf_parser::TypeKind::Extension {
        let name = crate::scope::reg_name(td, src);
        t.projects.entry(name).or_insert_with(|| project_of(td.span.file));
    }
    let _sg = crate::scope::enter_decl(td);
    for m in &td.members {
        if let Member::Nested(n) = m {
            type_project(n, src, t);
        }
    }
}

/// The instance lowered next has these type arguments.
pub(super) fn instance(t: &StructTable, env: TyEnv) {
    if ANY.get() {
        NOW.set(env.iter().map(|(_, ty)| of_type(t, *ty, 0)).fold(0, |a, b| a | b));
    }
}

fn of_type(t: &StructTable, ty: IrType, deep: u32) -> u64 {
    let of = |n: &str| t.projects.get(n).map_or(0, |p| seen_by(*p));
    if deep > 8 {
        return 0;
    }
    match ty {
        IrType::Struct(id) | IrType::Ref(id) => of_struct(t, id, deep, of),
        ty => names::name_of_targ(ty).map_or(0, |n| of(&n)),
    }
}

fn of_struct(t: &StructTable, id: StructId, deep: u32, of: impl Fn(&str) -> u64) -> u64 {
    if let Some((_, name, env)) = t.monos.iter().find(|m| m.0 == id) {
        return env.iter().fold(of(name), |a, (_, ty)| a | of_type(t, *ty, deep + 1));
    }
    let def = &t.defs[id.0 as usize];
    if t.projects.contains_key(&def.name) {
        return of(&def.name);
    }
    // (A tuple.)
    def.fields.iter().fold(0, |a, f| a | of_type(t, f.ty, deep + 1))
}
