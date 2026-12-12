//! The resolve pass: resolve `using` targets against the in-program
//! namespace/type tables, and report genuine in-program contradictions
//! (duplicate definitions). Type references that point outside this
//! program (corlib's `System`, primitive names) are recorded as
//! [`UsingRes::External`], *not* flagged — corlib lands in a later sprint,
//! so flagging them now would be noise, not signal.

use crate::fxmap::HashMap;

use newbf_parser::Modifier;

use crate::Diagnostic;
use crate::build::Builder;
use crate::intern::Symbol;
use crate::model::*;

impl Builder {
    /// Resolve usings and collect duplicate-definition diagnostics.
    pub(crate) fn resolve_and_check(&mut self) -> Vec<Diagnostic> {
        let mut diags = Vec::new();
        self.resolve_usings();
        self.check_duplicate_using_aliases(&mut diags);
        self.check_duplicate_types(&mut diags);
        self.check_duplicate_members(&mut diags);
        self.check_generic_method_guards(&mut diags);
        diags.sort_by_key(|d| (d.span.file.0, d.span.lo, d.span.hi));
        diags
    }

    fn resolve_usings(&mut self) {
        for i in 0..self.usings.len() {
            let res = match self.dotted_path(&self.usings[i].target) {
                Some(path) => self.resolve_dotted(&path),
                None => UsingRes::External,
            };
            self.usings[i].resolution = res;
        }
    }

    /// Resolve a dotted name to a namespace (preferred) or a type.
    fn resolve_dotted(&self, path: &[String]) -> UsingRes {
        let full = path.join(".");
        if let Some(&ns) = self.ns_index.get(&full) {
            return UsingRes::Namespace(ns);
        }
        // Try `prefix.Type`: the prefix names a namespace, the last segment
        // names a type within it.
        if let Some((last, prefix)) = path.split_last() {
            let prefix_full = prefix.join(".");
            if let Some(&ns) = self.ns_index.get(&prefix_full)
                && let Some(tid) = self.type_in_ns(ns, last)
            {
                return UsingRes::Type(tid);
            }
        }
        UsingRes::External
    }

    fn type_in_ns(&self, ns: NsId, name: &str) -> Option<TypeId> {
        self.namespaces[ns.0 as usize]
            .types
            .iter()
            .copied()
            .find(|&tid| self.interner.resolve(self.types[tid.0 as usize].name) == name)
    }

    /// The dotted segment names of a `TypeRef::Path`, or `None` if the
    /// target isn't a plain path (pointer/array/tuple/etc. — never a using
    /// target in well-formed code).
    fn dotted_path(&self, t: &TypeRef) -> Option<Vec<String>> {
        match t {
            TypeRef::Path { segments, .. } => Some(
                segments
                    .iter()
                    .map(|s| self.interner.resolve(s.name).to_string())
                    .collect(),
            ),
            _ => None,
        }
    }

    // ── duplicate diagnostics ──────────────────────────────────────────────

    fn check_duplicate_using_aliases(&self, diags: &mut Vec<Diagnostic>) {
        // Keyed per-file: the same alias name in two files is fine.
        let mut seen: HashMap<(u32, Symbol), ()> = HashMap::default();
        for u in &self.usings {
            if let Some(alias) = u.alias {
                let key = (u.file.0, alias);
                if seen.insert(key, ()).is_some() {
                    diags.push(Diagnostic {
                        span: u.span,
                        message: format!(
                            "duplicate using alias `{}`",
                            self.interner.resolve(alias)
                        ),
                    });
                }
            }
        }
    }

    /// Two definitional types (not extensions) sharing name + arity in the
    /// same container collide. Extensions reopen an existing type and are
    /// expected to repeat the name, so they're exempt.
    fn check_duplicate_types(&self, diags: &mut Vec<Diagnostic>) {
        // container key: (0, ns_id) for namespace-level, (1, type_id) for nested.
        let mut seen: HashMap<(u8, u32, Symbol, u32), ()> = HashMap::default();
        let empty = self.interner.empty();
        for t in &self.types {
            // Extensions reopen an existing type; anonymous types (empty
            // name) have no name to collide on — both are exempt. (N38: and a
            // namespace's `static { }` blocks, which are one type `{`.)
            if t.kind == TypeKindD::Extension || t.name == empty || self.interner.resolve(t.name) == "{" {
                continue;
            }
            let (ck, cid) = match t.enclosing_type {
                Some(tid) => (1u8, tid.0),
                None => (0u8, t.parent_ns.0),
            };
            let key = (ck, cid, t.name, t.arity);
            if seen.insert(key, ()).is_some() {
                let arity = if t.arity == 0 {
                    String::new()
                } else {
                    format!("<{}>", t.arity)
                };
                diags.push(Diagnostic {
                    span: t.span,
                    message: format!(
                        "duplicate type definition `{}{arity}`",
                        self.interner.resolve(t.name)
                    ),
                });
            }
        }
    }

    /// Within a type, field / property / enum-case names must be unique.
    /// Methods (and constructors) overload, so they're excluded.
    fn check_duplicate_members(&self, diags: &mut Vec<Diagnostic>) {
        let mut seen: HashMap<(u32, Symbol), ()> = HashMap::default();
        for m in &self.members {
            let dup_checked = match m {
                MemberDef::Field(_) | MemberDef::EnumCase(_) => true,
                // Indexer properties spell their name `this` and overload by
                // parameter signature, just like methods — exempt them. An
                // explicit interface implementation (`int IFoo.Bar => …`)
                // also doesn't collide with a same-named regular member.
                MemberDef::Property(p) => {
                    self.interner.resolve(p.name) != "this" && p.explicit_iface.is_none()
                }
                MemberDef::Method(_) => false,
            };
            if !dup_checked {
                continue;
            }
            let key = (m.owner().0, m.name());
            if seen.insert(key, ()).is_some() {
                diags.push(Diagnostic {
                    span: m.span(),
                    message: format!("duplicate member `{}`", self.interner.resolve(m.name())),
                });
            }
        }
    }

    /// Reject `virtual`/`override` **generic** methods (generic-methods doc §1,
    /// §6, task GM-A4): a generic method is monomorphized into a *family* of
    /// concrete functions, but a single vtable slot can hold only one
    /// implementation — there is no slot a polymorphic call could index into.
    /// Beef itself disallows this; we reject it loudly at the declaration so a
    /// programmer hits a real error rather than the silent direct (non-virtual)
    /// call the lowering would otherwise emit, which would skip dispatch.
    ///
    /// `[Comptime]` generic methods are NOT rejected here: they are legal Beef
    /// (the corlib uses them, e.g. `Enum.GetCount<T>()`) and only our v1 *lowering*
    /// cannot instantiate-and-fold them. That limitation is enforced at
    /// collection (the gen-method emission path refuses to register such a
    /// monomorph), keeping a clean def-graph here so the corpus ratchet holds.
    fn check_generic_method_guards(&self, diags: &mut Vec<Diagnostic>) {
        for m in &self.members {
            let MemberDef::Method(md) = m else { continue };
            if md.generic_params.is_empty() {
                continue;
            }
            // A generic method's own type parameters make it un-virtual: scan the
            // method's modifiers (not the owner's) for `virtual`/`override`.
            if let Some(kw) = md.modifiers.iter().find_map(|mo| match mo {
                Modifier::Virtual => Some("virtual"),
                Modifier::Override => Some("override"),
                _ => None,
            }) {
                diags.push(Diagnostic {
                    span: md.span,
                    message: format!(
                        "`{kw}` generic method `{}` is not supported: a generic method \
                         is monomorphized per type-argument and cannot occupy a vtable slot",
                        self.interner.resolve(md.name)
                    ),
                });
            }
        }
    }
}
