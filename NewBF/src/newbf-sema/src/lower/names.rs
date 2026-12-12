//! N37: the names of value types the IR does not tell apart.
//!
//! An int-backed enum is its number in the IR, and `uint8`/`char8` (and
//! `uint16`/`char16`, `uint32`/`char32`) are one type there. Formatting and
//! boxing need the type the source says, so this module reads it off the
//! source: the declared type of a local, a field, a property or a method, a
//! cast, and, for a member whose type is a type parameter (`list[i]`,
//! `n.Value`), the type argument the receiver was declared with.

use super::*;

/// What a member's declared type says.
#[derive(Clone, PartialEq)]
pub(super) enum MemberName {
    Plain,
    Named(String),
    /// Type parameter `i` of the generic type that declares it.
    Param(usize),
}

/// Member name facts, by `Type.member` (the indexer is `Type.this`). `None`:
/// two types of that name disagree.
#[derive(Default)]
pub(super) struct MemberNames {
    names: HashMap<String, Option<MemberName>>,
    targs: HashMap<String, Option<Vec<Option<String>>>>,
}

/// The name of the value type `ty`, when the IR loses it.
fn name_of_ty(ty: &AstType, src: &str, t: &StructTable) -> Option<String> {
    let AstType::Path { segments, .. } = ty else { return None };
    let seg = segments.last()?;
    if !seg.args.is_empty() {
        return None;
    }
    let n = seg.name.text(src);
    name_told(n, t).then(|| n.to_string())
}

fn name_told(n: &str, t: &StructTable) -> bool {
    matches!(n, "uint8" | "char8" | "char16" | "char32") || (t.enums.contains_key(n) && !t.payload_enums.contains_key(n))
}

/// The names of the type arguments of `ty`; of the element of an array, a
/// pointer or a `T?`.
fn targs_of_ty(ty: &AstType, src: &str, t: &StructTable) -> Vec<Option<String>> {
    match ty {
        AstType::Path { segments, .. } => match segments.last() {
            Some(s) => s.args.iter().map(|a| name_of_ty(a, src, t)).collect(),
            None => Vec::new(),
        },
        AstType::Array { inner, .. }
        | AstType::Pointer { inner, .. }
        | AstType::Nullable { inner, .. }
        | AstType::Sized { inner, .. } => vec![name_of_ty(inner, src, t)],
        AstType::Tuple { elems, .. } => elems.iter().map(|e| name_of_ty(e, src, t)).collect(),
        _ => Vec::new(),
    }
}

pub(super) fn register(items: &[Item], src: &str, t: &mut StructTable) {
    fn walk(td: &TypeDecl, src: &str, t: &mut StructTable) {
        let _sg = crate::scope::enter_decl(td);
        let owner = td.name.text(src);
        for m in &td.members {
            let (name, ty) = match m {
                Member::Method { name, return_ty, .. } => (name, return_ty),
                Member::Field { name, ty, .. } | Member::Property { name, ty, .. } => (name, ty),
                Member::Nested(n) => {
                    walk(n, src, t);
                    continue;
                }
                _ => continue,
            };
            let own = match ty {
                AstType::Path { segments, .. } if segments.len() == 1 => {
                    td.generic_params.iter().position(|g| g.name.text(src) == segments[0].name.text(src))
                }
                _ => None,
            };
            let said = match own {
                Some(i) => MemberName::Param(i),
                None => name_of_ty(ty, src, t).map_or(MemberName::Plain, MemberName::Named),
            };
            let targs = targs_of_ty(ty, src, t);
            let key = format!("{owner}.{}", name.text(src));
            // `T this[int]` beside `Span<T> this[IndexRange]`: the value's IR
            // type tells which one gave it.
            let indexer = name.text(src) == "this";
            let e = t.member_names.names.entry(key.clone()).or_insert_with(|| Some(said.clone()));
            if indexer && *e == Some(MemberName::Plain) {
                *e = Some(said.clone());
            }
            if !(indexer && said == MemberName::Plain) && e.as_ref() != Some(&said) {
                *e = None;
            }
            let e = t.member_names.targs.entry(key).or_insert_with(|| Some(targs.clone()));
            if e.as_ref() != Some(&targs) {
                *e = None;
            }
        }
    }
    for item in items {
        match item {
            Item::Namespace { body: Some(body), .. } => register(body, src, t),
            Item::Type(td) => walk(td, src, t),
            _ => {}
        }
    }
}

impl Lowerer<'_> {
    /// The simple name of the type `id`, without its type arguments.
    fn owner_name(&self, id: StructId) -> &str {
        let n = &self.structs.defs[id.0 as usize].name;
        let n = n.split('$').next().unwrap_or(n);
        n.rsplit('.').next().unwrap_or(n)
    }

    /// What the declaration of `id`'s member `name` (or its base's) says.
    fn member_fact<T: Clone>(&self, id: StructId, name: &str, map: &HashMap<String, Option<T>>) -> Option<T> {
        let mut cur = Some(id);
        while let Some(c) = cur {
            if let Some(f) = map.get(&format!("{}.{name}", self.owner_name(c))) {
                return f.clone();
            }
            cur = self.structs.bases[c.0 as usize];
        }
        None
    }

    /// The type a member is looked up in, and the receiver if it is a value.
    fn member_owner(&self, base: &Expr, src: &str) -> Option<StructId> {
        if let Expr::Ident(b) = strip_parens(base)
            && self.lookup(b.text(src)).is_none()
            && self.bare_member(b.text(src)).is_none()
            && let Some(&id) = self.structs.by_name.get(b.text(src))
        {
            return Some(id);
        }
        self.expr_struct_id(base, src)
    }

    fn member_name_of(&self, id: StructId, name: &str, recv: Option<&Expr>, src: &str) -> Option<String> {
        if self.is_tuple_struct(id) {
            let i = field_pos(self.structs, id, name).or_else(|| name.parse().ok())?;
            return self.targs_of_expr(recv?, src)?.get(i).cloned().flatten();
        }
        match self.member_fact(id, name, &self.structs.member_names.names)? {
            MemberName::Plain => None,
            MemberName::Named(n) => Some(n),
            MemberName::Param(i) => self.targs_of_expr(recv?, src)?.get(i).cloned().flatten(),
        }
    }

    /// The type arguments (an array's or a pointer's element) `e`'s type is
    /// written with.
    pub(super) fn targs_of_expr(&self, e: &Expr, src: &str) -> Option<Vec<Option<String>>> {
        let facts = &self.structs.member_names.targs;
        match strip_parens(e) {
            Expr::Ident(s) => {
                let n = s.text(src);
                if self.lookup(n).is_some() {
                    return self.local_targs.get(n).cloned();
                }
                self.member_fact(self.cur_type?, n, facts)
            }
            Expr::Member { base, name, .. } => self.member_fact(self.member_owner(base, src)?, name.text(src), facts),
            Expr::Call { callee, .. } => match strip_parens(callee) {
                Expr::Ident(_) | Expr::Member { .. } => self.targs_of_expr(callee, src),
                c @ Expr::Generic { .. } => self.targs_of_expr(c, src),
                _ => None,
            },
            // `new List<E>()`, `scope Span<E>(…)`.
            Expr::Generic { base, args, .. } if matches!(strip_parens(base), Expr::Ident(b) if self.structs.monos.iter().any(|(_, g, _)| g == b.text(src))) => {
                Some(args.iter().map(|a| name_of_ty(a, src, self.structs)).collect())
            }
            Expr::Prefix { kw: PrefixKw::New | PrefixKw::Scope, operand, .. } => self.targs_of_expr(operand, src),
            Expr::Cast { ty, .. } => Some(targs_of_ty(ty, src, self.structs)),
            Expr::Tuple { elems, .. } => Some(elems.iter().map(|e| self.named_of_expr(e, src)).collect()),
            _ => None,
        }
    }

    /// The name of `e`'s value type where the IR loses it: an int-backed
    /// enum, `uint8`, `char8`, `char16` or `char32`. `None` when it is none of
    /// these or the source does not say.
    pub(super) fn named_of_expr(&self, e: &Expr, src: &str) -> Option<String> {
        match strip_parens(e) {
            Expr::Char(_) => Some("char8".into()),
            Expr::Ident(s) => {
                let n = s.text(src);
                if self.lookup(n).is_some() {
                    return self.local_names.get(n).cloned();
                }
                let id = self.cur_type?;
                let this = Expr::This(*s);
                self.member_name_of(id, n, Some(&this), src).or_else(|| self.enum_of_expr(e, src))
            }
            Expr::Cast { ty, .. } => name_of_ty(ty, src, self.structs),
            Expr::Call { callee, args, .. } => match strip_parens(callee) {
                Expr::Ident(n) if self.lookup(n.text(src)).is_none() && args.len() == 1 && n.text(src) == "uint8" => Some("uint8".into()),
                Expr::Ident(n) if self.lookup(n.text(src)).is_none() => {
                    self.member_name_of(self.cur_type?, n.text(src), None, src).or_else(|| self.enum_of_expr(e, src))
                }
                Expr::Member { base, name, .. } => match self.member_owner(base, src) {
                    Some(id) => self.member_name_of(id, name.text(src), Some(base), src),
                    None => self.enum_of_expr(e, src),
                },
                _ => self.enum_of_expr(e, src),
            },
            Expr::Member { base, name, .. } => {
                if let Expr::Ident(b) = strip_parens(base)
                    && self.lookup(b.text(src)).is_none()
                    && self.structs.enums.get(b.text(src)).is_some_and(|c| c.contains_key(name.text(src)))
                {
                    return Some(b.text(src).to_string());
                }
                match self.member_owner(base, src) {
                    Some(id) => self.member_name_of(id, name.text(src), Some(base), src),
                    None => self.enum_of_expr(e, src),
                }
            }
            Expr::Index { base, .. } => match self.expr_struct_id(base, src) {
                Some(id) if !self.structs.sized_info.contains_key(&id) => self.member_name_of(id, "this", Some(base), src),
                _ => self.targs_of_expr(base, src)?.first().cloned().flatten(),
            },
            Expr::Unary { op: UnOp::Deref, operand, .. } => self.targs_of_expr(operand, src)?.first().cloned().flatten(),
            Expr::Ternary { then, els, .. } => {
                let (a, b) = (self.named_of_expr(then, src), self.named_of_expr(els, src));
                match (&a, &b) {
                    (Some(x), Some(y)) if x != y => None,
                    _ => a.or(b),
                }
            }
            // Flags: `a | .B`; arithmetic of `uint8`s stays one.
            Expr::Binary { op, lhs, rhs, .. } => {
                let (a, b) = (self.named_of_expr(lhs, src), self.named_of_expr(rhs, src));
                let arith = matches!(op, AstBin::Add | AstBin::Sub | AstBin::Mul | AstBin::Div | AstBin::Mod | AstBin::Shl | AstBin::Shr);
                match op {
                    AstBin::BitOr | AstBin::BitAnd | AstBin::BitXor => a.or(b),
                    _ if arith => a.or(b),
                    _ => None,
                }
            }
            Expr::Unary { op: UnOp::BitNot, operand, .. } => self.named_of_expr(operand, src),
            _ => None,
        }
    }

    /// Local `name` is declared with the type `ty` (a `var`'s initializer:
    /// [`Self::note_init_names`]).
    pub(super) fn note_ty_names(&mut self, name: &str, ty: &AstType, src: &str) {
        if let Some(n) = name_of_ty(ty, src, self.structs) {
            self.local_names.insert(name.to_string(), n);
        }
        self.local_targs.insert(name.to_string(), targs_of_ty(ty, src, self.structs));
    }

    pub(super) fn note_init_names(&mut self, name: &str, init: &Expr, src: &str) {
        if let Some(n) = self.named_of_expr(init, src) {
            self.local_names.insert(name.to_string(), n);
        }
        if let Some(t) = self.targs_of_expr(init, src) {
            self.local_targs.insert(name.to_string(), t);
        }
    }

    /// Keep the names of the elements of the tuple `v`, which `e` gave.
    pub(super) fn note_arg_targs(&mut self, v: &Value, t: IrType, e: &Expr, src: &str) {
        if let IrType::Struct(id) = t
            && self.is_tuple_struct(id)
            && let Some(t) = self.targs_of_expr(e, src)
        {
            self.arg_targs.push((v.clone(), t));
        }
    }

    /// Whether the compiler gives the struct `id` its text: a payload enum or
    /// a tuple.
    pub(super) fn has_value_text(&self, id: StructId) -> bool {
        self.is_tuple_struct(id) || self.structs.enum_cases.contains_key(&id)
    }

    /// Append the text of `v` to the String `out`, as upstream's generated
    /// `ToString`s do: `Case`, `Case(a, b)`, `(a, b)`; `fmt_arg` is the type
    /// `FormatArg`.
    pub(super) fn append_value_text(&mut self, v: Value, t: IrType, name: Option<String>, out: &Value, fmt_arg: IrType) {
        let Some(sid) = self.structs.by_name.get("String").copied() else { return };
        let lit = |lw: &mut Self, s: &str| lw.append_to_string(out.clone(), sid, Value::str(s.to_string()), IrType::Ptr);
        let own = matches!(t, IrType::Struct(id) if self.structs.methods[id.0 as usize].contains_key("ToString"));
        match t {
            IrType::Struct(id) if self.is_tuple_struct(id) && !own => {
                let said = self.arg_targs.iter().rev().find(|(a, _)| *a == v).map(|(_, t)| t.clone()).unwrap_or_default();
                let at = self.fb.alloca(t);
                self.fb.store(at.clone(), v);
                lit(self, "(");
                for i in 0..self.structs.defs[id.0 as usize].fields.len() {
                    if i > 0 {
                        lit(self, ", ");
                    }
                    let ft = self.structs.defs[id.0 as usize].fields[i].ty;
                    let a = self.fb.field_addr(at.clone(), id, i as u32);
                    let fv = self.fb.load(a, ft);
                    self.append_value_text(fv, ft, said.get(i).cloned().flatten(), out, fmt_arg);
                }
                lit(self, ")");
            }
            IrType::Struct(id) if !own && nullable_inner(self.structs, t).is_none() && self.structs.enum_cases.contains_key(&id) => {
                let at = self.fb.alloca(t);
                self.fb.store(at.clone(), v);
                let dt = self.structs.disc_ty(id);
                let a = self.fb.field_addr(at.clone(), id, 0);
                let disc = self.fb.load(a, dt);
                let done = self.fb.create_block("text.done");
                for (case, d, ptys) in self.structs.enum_cases[&id].clone() {
                    let (hit, next) = (self.fb.create_block("text.case"), self.fb.create_block("text.next"));
                    let c = self.fb.cmp(CmpPred::Eq, disc.clone(), Value::int(d as i128, dt));
                    self.fb.cond_br(c, hit, next);
                    self.fb.switch_to(hit);
                    lit(self, &case);
                    let said = self.structs.case_payload_tys.get(&(id, d)).cloned().unwrap_or_default();
                    for (j, pt) in ptys.iter().enumerate() {
                        lit(self, if j == 0 { "(" } else { ", " });
                        let a = self.fb.field_addr(at.clone(), id, (1 + j) as u32);
                        let pv = self.fb.load(a, *pt);
                        let n = said.get(j).filter(|n| name_told(n, self.structs)).cloned();
                        self.append_value_text(pv, *pt, n, out, fmt_arg);
                    }
                    if !ptys.is_empty() {
                        lit(self, ")");
                    }
                    self.fb.br(done);
                    self.fb.switch_to(next);
                }
                self.fb.br(done);
                self.fb.switch_to(done);
            }
            _ => {
                let enum_name = name.as_deref().filter(|n| t.is_int() && self.structs.enums.contains_key(n));
                if let Some(n) = enum_name {
                    let x = self.coerce(v, t, IrType::I64);
                    self.append_enum_name(x, out.clone(), n);
                    return;
                }
                let Some(sig) = self
                    .structs
                    .by_name
                    .get("NumberFormat")
                    .and_then(|nf| self.structs.methods[nf.0 as usize].get("AppendArg")?.first().cloned())
                else {
                    return;
                };
                if let Some(n) = name {
                    self.arg_boxes.push((v.clone(), n));
                }
                let a = self.make_format_arg(v, t, fmt_arg);
                self.fb.call(sig.full_name, vec![out.clone(), a], IrType::Void);
            }
        }
    }

    /// `for (var x in iter)`: the element of an array or of a collection of
    /// one type parameter; `for (let (k, v) in dict)`, and `kv.key` of a
    /// dictionary's entry.
    pub(super) fn note_loop_names(&mut self, name: Span, iter: &Expr, src: &str) {
        self.loop_names.clear();
        let Some(targs) = self.targs_of_expr(iter, src) else { return };
        let text = name.text(src);
        if let Some(inner) = text.strip_prefix('(') {
            let names = inner.trim_end_matches(')').split(',').filter_map(|p| p.split_whitespace().last());
            self.loop_names = names.map(str::to_string).zip(targs).map(|(n, t)| (n, t, Vec::new())).collect();
        } else if let [one] = targs.as_slice() {
            self.loop_names.push((text.to_string(), one.clone(), Vec::new()));
        } else {
            self.loop_names.push((text.to_string(), None, targs));
        }
    }

    /// Keep what is known of the locals for the body of the lambda or local
    /// function `sym`, which is lowered on its own.
    pub(super) fn keep_cap_names(&self, sym: &str) {
        if !self.local_names.is_empty() || !self.local_targs.is_empty() {
            let names = (self.local_names.clone(), self.local_targs.clone());
            self.structs.cap_names.borrow_mut().insert(sym.to_string(), names);
        }
    }

    pub(super) fn take_cap_name(&mut self, sym: &str, local: &str) {
        let names = self.structs.cap_names.borrow();
        let Some((names, targs)) = names.get(sym) else { return };
        if let Some(n) = names.get(local) {
            self.local_names.insert(local.to_string(), n.clone());
        }
        if let Some(t) = targs.get(local) {
            self.local_targs.insert(local.to_string(), t.clone());
        }
    }
}
