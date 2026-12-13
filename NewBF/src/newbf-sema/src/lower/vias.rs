//! N42: members that generic code asks of an interface or a base class, where
//! the type given for the parameter has another of the name.
//!
//! `class B : A { public new int M() => 2; }`, with `A : IFace` and
//! `int Call<T>(T t) where T : IFace => t.M()`: `Call(b)` gives `A`'s `M`, as
//! a call through the interface does. Lowering reads a generic body with `T`
//! put in, and would find `B`'s. The check pass, which reads the body as it is
//! written, marks the name (`M__nbvia0`, [`newbf_ir::VIA_MARK`]), and the types
//! get the member that is meant under the marked name too.

use super::*;

thread_local! {
    /// Each marked member: its name, and the simple name of the type whose it is.
    static VIAS: RefCell<Vec<(String, String)>> = const { RefCell::new(Vec::new()) };
}

pub(crate) fn set_vias(v: Vec<(String, String)>) {
    VIAS.with(|x| *x.borrow_mut() = v);
}

/// `Ns.Box$i64` is `Box`.
fn simple(name: &str) -> String {
    let name = name.split(['$', '<']).next().unwrap_or(name);
    newbf_ir::user_name(name.rsplit('.').next().unwrap_or(name)).into_owned()
}

/// Put the marked members into every type that has them. After the
/// inheritance, before the vtables.
pub(super) fn add(t: &mut StructTable) {
    let vias = VIAS.with(|v| v.borrow().clone());
    if vias.is_empty() {
        return;
    }
    t.has_vias = true;
    let mut new: Vec<(usize, String, Vec<MethodSig>)> = Vec::new();
    for (k, (name, of)) in vias.iter().enumerate() {
        for what in [name.clone(), format!("get_{name}"), format!("set_{name}"), format!("ref_{name}")] {
            let key = format!("{what}{}{k}", newbf_ir::VIA_MARK);
            for i in 0..t.defs.len() {
                // (A call on an interface goes by the slot as it is.)
                if !is_interface(t, StructId(i as u32))
                    && let Some(sigs) = meant(t, StructId(i as u32), &what, of) {
                    new.push((i, key.clone(), sigs));
                }
            }
        }
    }
    for (i, key, sigs) in new {
        t.methods[i].insert(key, sigs);
    }
}

/// The methods `name` that a value of type `id` has as an `of`.
fn meant(t: &StructTable, id: StructId, name: &str, of: &str) -> Option<Vec<MethodSig>> {
    let mut cur = Some(id);
    while let Some(c) = cur {
        let here = |n: &str| t.methods[c.0 as usize].get(n).cloned();
        if simple(&t.defs[c.0 as usize].name) == of {
            return here(name);
        }
        let ifaces = t.struct_ifaces.get(&c).unwrap_or(&t.iface_bases[c.0 as usize]);
        if let Some(iface) = ifaces.iter().copied().find(|i| simple(&t.defs[i.0 as usize].name) == of && !t.base_ifaces.contains_key(&(c, *i))) {
            if let Some(sig) = t.explicit_impls.get(&(c, iface, name.to_string())) {
                return Some(vec![sig.clone()]);
            }
            return here(name).or_else(|| {
                // The interface's own body. (A struct goes there in a box.)
                let i = iface.0 as usize;
                let class = matches!(t.kinds[c.0 as usize], StructKind::Ref);
                let all: Vec<MethodSig> = (t.imethods[i].iter().zip(&t.idefaults[i]))
                    .filter(|((n, _), _)| n == name)
                    .filter_map(|((_, sig), body)| Some(MethodSig { full_name: body.clone()?, ..sig.clone() }))
                    .collect();
                (class && !all.is_empty()).then_some(all)
            });
        }
        cur = t.bases[c.0 as usize];
    }
    t.methods[id.0 as usize].get(name).cloned()
}

/// The field that a marked name means: that of the class the `where` names,
/// whose fields come first in every class derived from it.
pub(super) fn field_of(t: &StructTable, id: StructId, name: &str) -> Option<usize> {
    let (plain, k) = name.split_once(newbf_ir::VIA_MARK)?;
    let of = VIAS.with(|v| Some(v.borrow().get(k.parse::<usize>().ok()?)?.1.clone()))?;
    let mut cur = Some(id);
    while let Some(c) = cur {
        if simple(&t.defs[c.0 as usize].name) == of {
            return field_pos(t, c, plain);
        }
        cur = t.bases[c.0 as usize];
    }
    None
}

/// The slot of the method that a marked name means: that of the type whose
/// method it is, for `id` may have another of the name in a slot of its own.
pub(super) fn slot_of(t: &StructTable, name: &str, sig: &MethodSig) -> Option<usize> {
    let (plain, _) = name.split_once(newbf_ir::VIA_MARK)?;
    match sig.params.first() {
        Some(IrType::Ref(of)) if sig.is_instance && !is_interface(t, *of) => vslot_of(t, *of, plain, sig),
        _ => None,
    }
}

impl Lowerer<'_> {
    /// Whether the type of `base` has the marked member `name`.
    pub(super) fn has_via(&self, base: &Expr, name: &str, src: &str) -> bool {
        let of = self.static_call_owner(base, src).or_else(|| self.expr_struct_id(base, src));
        of.is_some_and(|id| {
            ["", "get_", "set_"].iter().any(|p| self.structs.methods[id.0 as usize].contains_key(&format!("{p}{name}")))
                || field_of(self.structs, id, name).is_some()
        })
    }

    /// `t.P` without the mark, where the type has no such member apart.
    pub(super) fn without_via(&self, e: &Expr, src: &str) -> Option<Expr> {
        let Expr::Member { span, base, name, conditional } = e else { return None };
        let n = name.text(src).find(newbf_ir::VIA_MARK)?;
        (!self.has_via(base, name.text(src), src)).then(|| Expr::Member {
            span: *span,
            base: base.clone(),
            name: Span { hi: name.lo + n as u32, ..*name },
            conditional: *conditional,
        })
    }
}
