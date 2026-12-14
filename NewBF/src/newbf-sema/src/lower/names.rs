//! N37: the names of value types the IR does not tell apart.
//!
//! An int-backed enum is its number in the IR, and `uint8`/`char8` (and
//! `uint16`/`char16`, `uint32`/`char32`) are one type there. Formatting and
//! boxing need the type the source says, so this module reads it off the
//! source: the declared type of a local, a field, a property or a method, a
//! cast, and, for a member whose type is a type parameter (`list[i]`,
//! `n.Value`), the type argument the receiver was declared with.

use super::*;
use std::collections::BTreeSet;

/// What a member's declared type says.
#[derive(Clone, PartialEq)]
pub(super) enum MemberName {
    Plain,
    Named(String),
    /// Type parameter `i` of the generic type that declares it.
    Param(usize),
    /// Type parameter `i` of the generic method itself.
    OwnParam(usize),
}

/// Member name facts, by `Type.member` (the indexer is `Type.this`). `None`:
/// two types of that name disagree.
#[derive(Default)]
pub(super) struct MemberNames {
    names: HashMap<String, Option<MemberName>>,
    targs: HashMap<String, Option<Vec<Option<String>>>>,
}

/// What the type arguments of each monomorph are called, by its symbol and
/// the argument's number: `Show<E>` and `Show<int32>` are one function when
/// `E` is an `int32`. Lowering collects them as it meets the calls and the
/// types; a body that needs one uses those of the round before, and is lowered
/// again when they have changed.
#[derive(Default)]
struct TargNames {
    before: HashMap<String, BTreeSet<String>>,
    now: HashMap<String, BTreeSet<String>>,
    /// What one is called is also what the other is: a generic's `T` passed
    /// on to another generic.
    passed: HashSet<(String, String)>,
    asked: HashSet<String>,
    /// The monomorph being lowered, and how many of its type parameters are
    /// the owner's.
    mono: Option<(String, usize)>,
}

/// The monomorph whose members are lowered next.
pub(super) fn targs_of_mono(m: Option<(&str, usize)>) {
    TARG_NAMES.with(|t| t.borrow_mut().mono = m.map(|(s, n)| (s.to_string(), n)));
}

thread_local! {
    static TARG_NAMES: RefCell<TargNames> = RefCell::default();
    /// N40: the names of type arguments, by [`IrType::name_no`] less one.
    static NAMED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

pub(super) fn targ_names_start() {
    TARG_NAMES.with(|t| *t.borrow_mut() = TargNames::default());
    NAMED.with(|n| n.borrow_mut().clear());
}

/// The number type `ty` under the name `n`.
fn called(ty: IrType, n: String) -> IrType {
    if n == "uint8" || is_ptr_name(&n) || !ty.is_int() {
        return ty;
    }
    ty.named(NAMED.with(|all| {
        let mut all = all.borrow_mut();
        let at = all.iter().position(|x| *x == n).unwrap_or_else(|| {
            all.push(n);
            all.len() - 1
        });
        u16::try_from(at + 1).unwrap_or(0)
    }))
}

/// The type argument `e`, which lowers to the number `ty`, with its name.
pub(super) fn named_targ(e: &AstType, src: &str, t: &StructTable, env: &[(String, IrType)], ty: IrType) -> IrType {
    if !ty.is_int() {
        return ty;
    }
    if let AstType::Path { segments, .. } = e
        && let [seg] = segments.as_slice()
        && seg.args.is_empty()
        && let Some((_, bound)) = env.iter().find(|(n, _)| n == seg.name.text(src))
    {
        return *bound;
    }
    match name_of_ty(e, src, t) {
        Some(n) => called(ty, n),
        None => match t.expand_alias(e, src, env) {
            Some((target, tsrc, aenv)) => named_targ(&target, &tsrc, t, &aenv, ty),
            None => match e {
                AstType::Path { segments, .. } => {
                    segments.last().and_then(|s| t.aliases.get(s.name.text(src))).copied().filter(|a| a.plain() == ty).unwrap_or(ty)
                }
                _ => ty,
            },
        },
    }
}

/// The name of the type argument `ty`.
pub(super) fn name_of_targ(ty: IrType) -> Option<String> {
    let at = usize::from(ty.name_no()).checked_sub(1)?;
    NAMED.with(|n| n.borrow().get(at).cloned())
}

/// The end of a lowering round: whether another one is needed.
pub(super) fn targ_names_round() -> bool {
    TARG_NAMES.with(|t| {
        let t = &mut *t.borrow_mut();
        let passed = std::mem::take(&mut t.passed);
        loop {
            let mut more = false;
            for (from, to) in &passed {
                let Some(names) = t.now.get(from).cloned() else { continue };
                let there = t.now.entry(to.clone()).or_default();
                let n = there.len();
                there.extend(names);
                more |= there.len() > n;
            }
            if !more {
                break;
            }
        }
        // (N42: a plain number answers as nothing known does.)
        let told = |of: &HashMap<String, BTreeSet<String>>, k: &String| {
            of.get(k).filter(|n| n.len() > 1 || n.first().is_some_and(|n| !n.is_empty())).cloned()
        };
        let changed = t.asked.iter().any(|k| told(&t.before, k) != told(&t.now, k));
        t.before = std::mem::take(&mut t.now);
        t.asked.clear();
        t.mono = None;
        changed
    })
}

/// Type argument `i` of the monomorph `sym` is a `name` (a plain number: "").
fn note_targ(sym: &str, i: usize, name: &str) {
    TARG_NAMES.with(|t| {
        let t = &mut *t.borrow_mut();
        let key = format!("{sym}/{i}");
        match t.now.get_mut(&key) {
            Some(s) if s.contains(name) => {}
            Some(s) => {
                s.insert(name.to_string());
            }
            None => {
                t.now.insert(key, BTreeSet::from([name.to_string()]));
            }
        }
    });
}

/// The int-backed enum parameter `k` of the method `full_name` is declared
/// with, or the type argument it stands for.
pub(super) fn param_enum(t: &StructTable, full_name: &str, k: usize) -> Option<String> {
    let n = t.param_enum_tys.get(full_name)?.get(k)?;
    // N41: `Tools.Align`.
    let n = match n.rsplit_once('.') {
        Some((_, last)) if t.enums.contains_key(last) => &last.to_string(),
        _ => n,
    };
    if t.enums.contains_key(n.as_str()) {
        return (!t.payload_enums.contains_key(n.as_str())).then(|| n.clone());
    }
    if t.monos.is_empty() || n.len() > 40 || !n.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return None;
    }
    let own = t.gen_method_monos.iter().find(|m| m.sym == full_name);
    if let Some(m) = own
        && let Some(told) = m.env.iter().rfind(|(p, _)| p == n).and_then(|(_, ty)| name_of_targ(*ty))
    {
        return t.enums.contains_key(told.as_str()).then_some(told);
    }
    let of_method = own.and_then(|m| {
        let outer = m.owner.and_then(|o| t.monos.iter().find(|(id, _, _)| *id == o)).map_or(0, |m| m.2.len());
        let i = m.env.iter().rposition(|(p, t)| p == n && t.is_int())?.checked_sub(outer)?;
        Some(format!("{full_name}/{i}"))
    });
    let key = of_method.or_else(|| {
        let owner = full_name.rsplit_once('.')?.0;
        let (_, _, env) = t.monos.iter().find(|(id, _, _)| t.prefixes[id.0 as usize].trim_end_matches('.') == owner)?;
        let i = env.iter().position(|(p, t)| p == n && t.is_int())?;
        if let Some(n) = name_of_targ(env[i].1) {
            return Some(format!("={n}"));
        }
        Some(format!("{}/{i}", owner.rsplit('.').next().unwrap_or(owner)))
    })?;
    if let Some(n) = key.strip_prefix('=') {
        return t.enums.contains_key(n).then(|| n.to_string());
    }
    targ_of_key(t, key)
}

/// The enum the member `name` of `id` (a field, or a method's result) is
/// declared with.
pub(super) fn member_enum(structs: &StructTable, id: StructId, name: &str) -> Option<String> {
    let full = &structs.defs[id.0 as usize].name;
    let owner = full.split('$').next().unwrap_or(full);
    let owner = owner.rsplit('.').next().unwrap_or(owner);
    match structs.member_names.names.get(&format!("{owner}.{name}"))?.as_ref()? {
        MemberName::Named(n) => Some(n.clone()),
        _ => None,
    }
}

/// [`param_enum`], or the name of a number that has a `Type` of its own.
pub(super) fn param_named(t: &StructTable, full_name: &str, k: usize) -> Option<String> {
    let told = || t.param_enum_tys.get(full_name)?.get(k).filter(|n| named_type_spec(n).is_some()).cloned();
    param_enum(t, full_name, k).or_else(told)
}

/// The enum the type argument `i` of the generic instance `mono` is.
pub(super) fn targ_name(t: &StructTable, mono: &str, i: usize) -> Option<String> {
    let of = t.by_name.raw(mono).and_then(|&id| t.monos.iter().find(|m| m.0 == id));
    if let Some(n) = of.and_then(|m| m.2.get(i)).and_then(|(_, ty)| name_of_targ(*ty)) {
        return t.enums.contains_key(n.as_str()).then_some(n);
    }
    targ_of_key(t, format!("{}/{i}", mono.rsplit('.').next().unwrap_or(mono)))
}

fn targ_of_key(t: &StructTable, key: String) -> Option<String> {
    TARG_NAMES.with(|names| {
        let names = &mut *names.borrow_mut();
        let found: Vec<String> =
            names.before.get(&key).into_iter().flatten().filter(|n| t.enums.contains_key(n.as_str())).cloned().collect();
        names.asked.insert(key);
        if let [one] = found.as_slice() { Some(one.clone()) } else { None }
    })
}

/// The type `Name<args>` is written somewhere.
pub(super) fn note_type_targs(mangled: &str, args: &[AstType], tys: &[IrType], src: &str, t: &StructTable, env: &[(String, IrType)]) {
    for (i, (a, ty)) in args.iter().zip(tys).enumerate() {
        if !loses(t, *ty) {
            continue;
        }
        let AstType::Path { segments, .. } = a else {
            note_targ(mangled, i, &made_of(a, src, t, env).or_else(|| name_of_ty(a, src, t)).unwrap_or_default());
            continue;
        };
        let name = segments[0].name.text(src);
        match env.iter().position(|(n, _)| segments.len() == 1 && n == name) {
            None => note_targ(mangled, i, &name_of_ty(a, src, t).unwrap_or_default()),
            Some(p) => TARG_NAMES.with(|t| {
                let t = &mut *t.borrow_mut();
                if let Some((m, outer)) = &t.mono
                    && let Some(p) = p.checked_sub(*outer)
                {
                    t.passed.insert((format!("{m}/{p}"), format!("{mangled}/{i}")));
                }
            }),
        }
    }
}

/// Whether the IR type of a value does not say all that its own does.
pub(super) fn loses(t: &StructTable, ty: IrType) -> bool {
    let tuple = |ty: IrType| matches!(ty, IrType::Struct(id) if t.defs[id.0 as usize].name.starts_with("$tuple$"));
    ty.is_int() || ty == IrType::Ptr || tuple(ty) || nullable_inner(t, ty).is_some_and(tuple)
}

/// N42: the names in that of a tuple, `(Col,,(char8,))`.
fn names_in(name: &str) -> Option<Vec<Option<String>>> {
    let inner = name.strip_prefix('(')?.strip_suffix(')')?;
    let (mut deep, mut from, mut out) = (0, 0, Vec::new());
    for (i, c) in inner.char_indices().chain([(inner.len(), ',')]) {
        match c {
            '(' => deep += 1,
            ')' => deep -= 1,
            ',' if deep == 0 => {
                out.push(Some(inner[from..i].to_string()).filter(|n| !n.is_empty()));
                from = i + 1;
            }
            _ => {}
        }
    }
    Some(out)
}

/// The name of a tuple whose elements are called so; none where none is.
fn tuple_name(elems: &[Option<String>]) -> Option<String> {
    let names: Vec<&str> = elems.iter().map(|n| n.as_deref().filter(|n| !is_ptr_name(n) && !n.contains('\'')).unwrap_or("")).collect();
    names.iter().any(|n| !n.is_empty()).then(|| format!("({})", names.join(",")))
}

/// The name of the value type `ty`, when the IR loses it.
/// N40: what any `T[]` is called here. [`Lowerer::told`] does not tell it.
/// N42: of which elements may follow ([`made_of`]), as it does `*`, what a
/// pointer is called.
const ARRAY: &str = "[]";

/// A name that tells an array or a pointer, which show as nothing.
pub(super) fn is_ptr_name(n: &str) -> bool {
    n.starts_with(ARRAY) || n.starts_with('*')
}

/// What a type parameter that is a pointer or an array is here.
type PtrName<'a> = &'a dyn Fn(&str) -> Option<(String, String)>;

/// N42: the symbol and the name of the `Type` of `ty`, a pointer's or an
/// array's too. `None` for what has none.
pub(super) fn type_key(ty: &AstType, src: &str, t: &StructTable, env: &[(String, IrType)], ptr: PtrName) -> Option<(String, String)> {
    let with = |inner: &AstType, end: String| type_key(inner, src, t, env, ptr).map(|(k, n)| (k + &end, n + &end));
    match ty {
        AstType::Pointer { inner, .. } => return with(inner, "*".into()),
        AstType::Array { inner, rank, .. } => return with(inner, format!("[{}]", ",".repeat(*rank as usize - 1))),
        AstType::Sized { inner, .. } => {
            // (`int[2][3]`: two of three.)
            let (mut at, mut of, mut dims) = (lower_ty_env(ty, src, t, env), &**inner, String::new());
            loop {
                let IrType::Struct(id) = at else { return None };
                let (el, n) = *t.sized_info.get(&id)?;
                dims += &format!("[{n}]");
                let AstType::Sized { inner, .. } = of else { break };
                (at, of) = (el, inner);
            }
            return with(of, dims);
        }
        AstType::Tuple { elems, names, .. } => {
            let mut all = Vec::new();
            for (i, e) in elems.iter().enumerate() {
                let (k, n) = type_key(e, src, t, env, ptr)?;
                let end = names.get(i).copied().flatten().map_or_else(String::new, |s| format!(" {}", s.text(src)));
                all.push((k + &end, n + &end));
            }
            let (k, n): (Vec<_>, Vec<_>) = all.into_iter().unzip();
            return Some((format!("({})", k.join(",")), format!("({})", n.join(", "))));
        }
        AstType::Function { params, return_ty, is_delegate, .. } => {
            let all = params.iter().chain([&**return_ty]).map(|p| type_key(p, src, t, env, ptr)).collect::<Option<Vec<_>>>()?;
            let word = if *is_delegate { "delegate" } else { "function" };
            let (k, mut n): (Vec<_>, Vec<_>) = all.into_iter().unzip();
            let ret = n.pop()?;
            return Some((format!("{word}({})", k.join(",")), format!("{word} {ret}({})", n.join(", "))));
        }
        AstType::Path { segments, .. } if segments.last().is_some_and(|s| s.name.text(src) == "void") => return Some(("void".into(), "void".into())),
        _ => {}
    }
    if let AstType::Path { segments, .. } = ty
        && let [seg] = segments.as_slice()
        && env.iter().any(|(n, _)| n == seg.name.text(src))
        && let Some(of) = ptr(seg.name.text(src))
    {
        return Some(of);
    }
    let r = lower_ty_env(ty, src, t, env);
    let spec = |s: ValueTypeSpec| (s.0, newbf_ir::user_name(&s.1).into_owned());
    if let IrType::Ref(id) = r {
        return Some((type_global_name(&t.prefixes[id.0 as usize]), full_shown_name(t, id.0 as usize)));
    }
    if r.is_int()
        && let Some(n) = name_of_targ(r).or_else(|| name_of_ty(ty, src, t))
    {
        return Some(spec(if t.enums.contains_key(n.as_str()) { enum_type_spec(t, &n) } else { named_type_spec(&n).or_else(|| value_type_spec(t, r))? }));
    }
    value_type_spec(t, r).map(spec)
}

/// What a type argument `ty` that is a pointer or an array is called.
fn made_of(ty: &AstType, src: &str, t: &StructTable, env: &[(String, IrType)]) -> Option<String> {
    let of = || type_key(ty, src, t, env, &|_| None).map_or_else(String::new, |(k, n)| format!("{k}|{n}"));
    match ty {
        AstType::Array { .. } => Some(format!("{ARRAY}{}", of())),
        AstType::Pointer { .. } => Some(format!("*{}", of())),
        _ => None,
    }
}

pub(super) fn name_of_ty(ty: &AstType, src: &str, t: &StructTable) -> Option<String> {
    // (Where it begins is not where its block does: `gives_freed_array`.)
    if let AstType::Array { .. } = ty {
        return Some(ARRAY.into());
    }
    if let AstType::Tuple { elems, .. } = ty {
        return tuple_name(&elems.iter().map(|e| name_of_ty(e, src, t)).collect::<Vec<_>>());
    }
    // (A `(Col, int)?` is called what its value is.)
    if let AstType::Nullable { inner, .. } = ty {
        return name_of_ty(inner, src, t).filter(|n| n.starts_with('('));
    }
    let AstType::Path { segments, .. } = ty else { return None };
    let seg = segments.last()?;
    if !seg.args.is_empty() {
        return None;
    }
    let n = seg.name.text(src);
    // N40: of several enums of one name, the one meant here.
    if let Some(reg) = crate::scope::rn_ty(ty, src)
        && reg != n
        && t.enums.raw(&reg).is_some()
        && t.payload_enums.raw(&reg).is_none()
    {
        return Some(reg);
    }
    name_told(n, t).then(|| n.to_string())
}

fn name_told(n: &str, t: &StructTable) -> bool {
    matches!(n, "uint8" | "char8" | "char16" | "char32" | "int64" | "uint64") || (t.enums.contains_key(n) && !t.payload_enums.contains_key(n))
}

/// The names of the type arguments of `ty`, by `name`; of the element of an
/// array, a pointer or a `T?`.
fn targs_by(ty: &AstType, name: &dyn Fn(&AstType) -> Option<String>) -> Vec<Option<String>> {
    match ty {
        AstType::Path { segments, .. } => match segments.last() {
            Some(s) => s.args.iter().map(name).collect(),
            None => Vec::new(),
        },
        AstType::Array { inner, .. }
        | AstType::Pointer { inner, .. }
        | AstType::Nullable { inner, .. }
        | AstType::Sized { inner, .. } => vec![name(inner)],
        AstType::Tuple { elems, .. } => elems.iter().map(name).collect(),
        _ => Vec::new(),
    }
}

pub(super) fn register(items: &[Item], src: &str, t: &mut StructTable) {
    fn walk(td: &TypeDecl, src: &str, t: &mut StructTable) {
        let _sg = crate::scope::enter_decl(td);
        let owner = crate::scope::reg_name(td, src);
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
            let of_method = match (m, ty) {
                (Member::Method { generic_params, .. }, AstType::Path { segments, .. }) if segments.len() == 1 => {
                    generic_params.iter().position(|g| g.name.text(src) == segments[0].name.text(src))
                }
                _ => None,
            };
            let own = match ty {
                AstType::Path { segments, .. } if segments.len() == 1 => {
                    td.generic_params.iter().position(|g| g.name.text(src) == segments[0].name.text(src))
                }
                _ => None,
            };
            let said = match (of_method, own) {
                (Some(i), _) => MemberName::OwnParam(i),
                (_, Some(i)) => MemberName::Param(i),
                _ => name_of_ty(ty, src, t).map_or(MemberName::Plain, MemberName::Named),
            };
            // A type parameter of the type itself is `'T` ([`Lowerer::told`]).
            let targs = targs_by(ty, &|a| {
                let n = a.span().text(src);
                if td.generic_params.iter().any(|g| g.name.text(src) == n) { Some(format!("'{n}")) } else { name_of_ty(a, src, t) }
            });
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
    /// The name of the type `ty`, written here. A type parameter `T` that
    /// stands for an integer is `'T` until somebody asks ([`Self::told`]).
    fn ty_name(&self, ty: &AstType, src: &str) -> Option<String> {
        if let AstType::Path { segments, .. } = ty
            && let [seg] = segments.as_slice()
            && seg.args.is_empty()
            && let Some(t) = self.lookup_generic_param(seg.name.text(src))
        {
            return loses(self.structs, t).then(|| format!("'{}", seg.name.text(src)));
        }
        // (A tuple's are told here: `(A, B)` is none of this code's own.)
        if let AstType::Tuple { elems, .. } = ty {
            return tuple_name(&elems.iter().map(|e| self.told(self.ty_name(e, src), None)).collect::<Vec<_>>());
        }
        made_of(ty, src, self.structs, self.env).or_else(|| name_of_ty(ty, src, self.structs))
    }

    fn ty_targs(&self, ty: &AstType, src: &str) -> Vec<Option<String>> {
        targs_by(ty, &|a| self.ty_name(a, src))
    }

    /// The names type parameter `p` of the code being lowered has.
    fn targ_key(&self, p: &str) -> Option<String> {
        let sym = self.fb.name();
        // N42: of a generic local function.
        if let Some((base, _)) = sym.strip_prefix("$localfn").and_then(|s| s.split_once(['{', '<']))
            && let Some((gps, ..)) = self.structs.gen_local_fns.get(&format!("$localfn{base}"))
            && let Some(i) = gps.iter().position(|g| g == p)
        {
            return Some(format!("{sym}/{i}"));
        }
        let of_type = self.structs.monos.iter().find(|(m, _, _)| Some(*m) == self.cur_type);
        let outer = of_type.map_or(0, |m| m.2.len());
        if let Some(m) = self.structs.gen_method_monos.iter().find(|m| m.sym == sym)
            && let Some(i) = m.env.iter().rposition(|(n, _)| n == p)
        {
            let outer = if m.owner.is_some() && m.env.len() > outer { outer } else { 0 };
            if i >= outer {
                return Some(format!("{sym}/{}", i - outer));
            }
        }
        let (id, _, env) = of_type?;
        let i = env.iter().position(|(n, _)| n == p)?;
        let name = &self.structs.defs[id.0 as usize].name;
        Some(format!("{}/{i}", name.rsplit('.').next().unwrap_or(name)))
    }

    /// A name somebody needs now: what the type parameter `'T` is called in
    /// the calls and types that use this code; with `at`, an error when they
    /// do not agree.
    pub(super) fn told(&self, name: Option<String>, at: Option<(Span, &str)>) -> Option<String> {
        let name = name?;
        let Some(p) = name.strip_prefix('\'') else { return Some(name).filter(|n| !is_ptr_name(n)) };
        if let Some(n) = self.env.iter().find(|(n, _)| n == p).and_then(|(_, t)| name_of_targ(*t)) {
            return Some(n);
        }
        if let Some((_, n)) = self.mixin_targs.iter().rev().find(|(g, _)| g == p) {
            return n.clone().filter(|n| !is_ptr_name(n));
        }
        let key = self.targ_key(p)?;
        let names = TARG_NAMES.with(|t| {
            let t = &mut *t.borrow_mut();
            let names = t.before.get(&key).cloned().unwrap_or_default();
            t.asked.insert(key);
            names.into_iter().map(|n| if is_ptr_name(&n) { String::new() } else { n }).collect::<BTreeSet<_>>()
        });
        // (`int64` and `int` look the same: where both are meant, `int`.)
        if names.iter().all(|n| matches!(n.as_str(), "" | "int64")) || names.iter().all(|n| matches!(n.as_str(), "" | "uint64")) {
            return (names.len() == 1).then(|| names.first().cloned()).flatten().filter(|n| !n.is_empty());
        }
        let mut it = names.iter();
        let first = it.next()?;
        if let (Some(second), Some((at, src))) = (it.next(), at) {
            let show = |n: &str| if n.is_empty() { "a number".to_string() } else { format!("`{n}`") };
            self.diag_at(at, src, &format!(
                "`{p}` is {} here and {} elsewhere, which are one type in NewBF's generics: it cannot tell which to show or box",
                show(second), show(first)
            ));
            return None;
        }
        (names.len() == 1 && !first.is_empty()).then(|| first.clone())
    }

    /// The name of `e`'s value type where the IR loses it: an int-backed
    /// enum, `uint8`, `char8`, `char16` or `char32`. `None` when it is none of
    /// these or the source does not say.
    pub(super) fn named_of_expr(&self, e: &Expr, src: &str) -> Option<String> {
        self.told(self.raw_name(e, src), Some((e.span(), src))).filter(|n| !n.starts_with('('))
    }

    /// N40: whether `e`, which is about to be freed, is a `T[]`: by its own
    /// type, or by what its type parameter stands for here.
    pub(super) fn gives_freed_array(&self, e: &Expr, src: &str) -> bool {
        let Some(n) = self.raw_name(e, src) else { return false };
        match n.strip_prefix('\'') {
            Some(p) => self.stands_for_array(p, e, src),
            None => n.starts_with(ARRAY),
        }
    }

    fn stands_for_array(&self, p: &str, e: &Expr, src: &str) -> bool {
        if let Some((_, n)) = self.mixin_targs.iter().rev().find(|(g, _)| g == p) {
            return n.as_ref().is_some_and(|n| n.starts_with(ARRAY));
        }
        let Some(key) = self.targ_key(p) else { return false };
        let names = TARG_NAMES.with(|t| {
            let t = &mut *t.borrow_mut();
            let names = t.before.get(&key).cloned().unwrap_or_default();
            t.asked.insert(key);
            names
        });
        let arrays = names.iter().any(|n| n.starts_with(ARRAY));
        if arrays && names.iter().any(|n| !n.starts_with(ARRAY)) {
            self.diag_at(e.span(), src, &format!("`{p}` is an array here and a pointer elsewhere, which are one type in NewBF's generics: it cannot tell which to free"));
        }
        arrays
    }

    /// N42: the same of any `p` the IR does not tell from another.
    pub(super) fn targ_type(&self, p: &str) -> Option<(String, String)> {
        if self.lookup_generic_param(p)? == IrType::Ptr {
            return self.ptr_targ(p).ok().flatten();
        }
        let n = self.told(Some(format!("'{p}")), None)?;
        let s = if self.structs.enums.contains_key(n.as_str()) { enum_type_spec(self.structs, &n) } else { named_type_spec(&n)? };
        Some((s.0, newbf_ir::user_name(&s.1).into_owned()))
    }

    /// N42: the `Type` of the pointer or the array that the type parameter
    /// `p` is here; `Err` where it is several.
    pub(super) fn ptr_targ(&self, p: &str) -> Result<Option<(String, String)>, ()> {
        let names = self.ptr_names(p);
        if names.len() > 1 {
            return Err(());
        }
        let of = names.first().and_then(|n| n.strip_prefix(ARRAY).or_else(|| n.strip_prefix('*'))?.split_once('|'));
        Ok(of.map(|(k, n)| (k.to_string(), n.to_string())))
    }

    fn ptr_names(&self, p: &str) -> BTreeSet<String> {
        if let Some((_, n)) = self.mixin_targs.iter().rev().find(|(g, _)| g == p) {
            return n.iter().cloned().collect();
        }
        let Some(key) = self.targ_key(p) else { return BTreeSet::new() };
        TARG_NAMES.with(|t| {
            let t = &mut *t.borrow_mut();
            let names = t.before.get(&key).cloned().unwrap_or_default();
            t.asked.insert(key);
            names
        })
    }

    /// N42: the name `n` as the caller of a mixin knows it, whose own `T` the
    /// mixin does not.
    fn name_here(&self, n: Option<String>) -> Option<String> {
        let n = n?;
        match n.strip_prefix('\'') {
            Some(p) if self.lookup_generic_param(p) == Some(IrType::Ptr) => {
                let names = self.ptr_names(p);
                (names.len() == 1).then(|| names.into_iter().next()).flatten().filter(|n| !n.is_empty())
            }
            Some(_) => self.told(Some(n), None),
            None => Some(n),
        }
    }

    /// What the mixin being written out calls its `T`, for `'T`.
    fn of_mixin(&self, n: String) -> Option<String> {
        match n.strip_prefix('\'').and_then(|p| self.mixin_targs.iter().rev().find(|(g, _)| g == p)) {
            Some((_, told)) => told.clone(),
            None => Some(n),
        }
    }

    /// The type parameter `g` of a mixin is `t`, as `name` says.
    pub(super) fn mixin_targ_named(&mut self, g: &str, t: IrType, name: Option<String>) -> (String, IrType) {
        let n = self.name_here(name);
        self.mixin_targs.push((g.to_string(), n.clone()));
        (g.to_string(), match n {
            Some(n) if !n.starts_with('(') => called(t, n),
            _ => t,
        })
    }

    /// What `g`, in the type `of` of the parameter that `e` is given for, is.
    pub(super) fn mixin_targ_by(&self, of: &AstType, g: &str, e: &Expr, src: &str, body_src: &str) -> Option<String> {
        let AstType::Path { segments, .. } = of else { return None };
        let last = segments.last()?;
        if last.args.is_empty() {
            return (last.name.text(body_src) == g).then(|| self.raw_name(e, src)).flatten();
        }
        let at = last.args.iter().position(|a| matches!(a, AstType::Path { segments, .. } if segments.len() == 1 && segments[0].name.text(body_src) == g))?;
        self.targs_of_expr(e, src)?.get(at)?.clone()
    }

    pub(super) fn mixin_targ_of(&self, ty: &AstType, src: &str) -> Option<String> {
        self.ty_name(ty, src)
    }

    /// The local `local` is the field `field` of `id`.
    pub(super) fn note_member_targs(&mut self, local: &str, id: StructId, field: &str) {
        if let Some(t) = self.member_fact(id, field, &self.structs.member_names.targs) {
            self.local_targs.insert(local.to_string(), t);
        }
        let this = Expr::This(Span { file: FileId(0), lo: 0, hi: 0 });
        if let Some(n) = self.member_name_of(id, field, Some(&this), "") {
            self.local_names.insert(local.to_string(), n);
        }
    }

    /// What the argument `e` of a mixin is called. (In the mixin this code's
    /// `T` is not known: whether it is an array is told here.)
    pub(super) fn said_name(&self, e: &Expr, src: &str) -> Option<String> {
        self.array_or(self.raw_name(e, src)?, e, src)
    }

    /// N42: `t`, that the argument `e` has told a type parameter to be, with
    /// its name.
    pub(super) fn targ_by(&self, t: IrType, e: &Expr, src: &str) -> IrType {
        match t.is_int().then(|| self.quiet_name_of(e, src)).flatten() {
            Some(n) => called(t, n),
            None => t,
        }
    }

    pub(super) fn said_targs(&self, e: &Expr, src: &str) -> Option<Vec<Option<String>>> {
        Some(self.targs_of_expr(e, src)?.into_iter().map(|n| self.array_or(n?, e, src)).collect())
    }

    fn array_or(&self, n: String, e: &Expr, src: &str) -> Option<String> {
        match n.strip_prefix('\'') {
            Some(p) if self.env.iter().any(|(n, t)| n == p && *t == IrType::Ptr) => self.stands_for_array(p, e, src).then(|| ARRAY.into()),
            _ => Some(n),
        }
    }

    /// The same, and no name where a type parameter has several.
    pub(super) fn quiet_name_of(&self, e: &Expr, src: &str) -> Option<String> {
        self.told(self.raw_name(e, src), None).filter(|n| !n.starts_with('('))
    }

    /// The name of the first type argument of `e`'s type: a `T?`'s.
    pub(super) fn inner_name(&self, e: &Expr, src: &str) -> Option<String> {
        let at = Some((e.span(), src));
        match self.targs_of_expr(e, src).and_then(|t| t.into_iter().next()) {
            Some(n) => self.told(n, at),
            None => self.told(self.raw_name(e, src), at).filter(|n| n.starts_with('(')),
        }
    }

    /// The names of the type arguments of the call `callee(args)` of a generic
    /// method: those written, or those of the arguments. `None`: not known.
    fn call_targ_names(&self, name: &str, targs: Option<&[AstType]>, args: &[Expr], src: &str) -> Vec<Option<String>> {
        if let Some(t) = targs {
            return t.iter().map(|a| Some(self.ty_name(a, src).unwrap_or_default())).collect();
        }
        let Some(shape) = self.structs.gen_shapes.get(name).and_then(|v| v.iter().find(|s| s.required <= args.len())) else {
            return Vec::new();
        };
        (0..shape.arity)
            .map(|i| {
                if let Some(Some(a)) = shape.from.get(i) {
                    return Some(self.raw_name(args.get(*a)?, src).unwrap_or_default());
                }
                let (a, _, at) = shape.nested.get(i)?.as_ref()?;
                Some(self.targs_of_expr(args.get(*a)?, src)?.get(*at)?.clone().unwrap_or_default())
            })
            .collect()
    }

    /// A call of the generic method whose symbol is `sym` is lowered.
    pub(super) fn note_call_targs(&self, sym: &str, name: &str, argtys: &[IrType], targs: Option<&[AstType]>, args: &[Expr], src: &str) {
        if !argtys.iter().any(|t| loses(self.structs, *t)) {
            return;
        }
        for (i, n) in self.call_targ_names(name, targs, args, src).into_iter().enumerate() {
            let Some(n) = n else { continue };
            if !argtys.get(i).is_some_and(|t| loses(self.structs, *t)) {
                continue;
            }
            let Some(n) = self.of_mixin(n) else { continue };
            let Some(p) = n.strip_prefix('\'') else {
                note_targ(sym, i, &n);
                continue;
            };
            let Some(key) = self.targ_key(p) else { continue };
            TARG_NAMES.with(|t| t.borrow_mut().passed.insert((key, format!("{sym}/{i}"))));
        }
    }

    /// N42: the same of the instance `sym` of a generic local function.
    pub(super) fn note_local_targs(&self, sym: &str, tys: &[IrType], targs: Option<&[AstType]>, src: &str) {
        for (i, t) in targs.unwrap_or_default().iter().enumerate().filter(|(i, _)| tys.get(*i).is_some_and(|t| loses(self.structs, *t))) {
            let n = self.ty_name(t, src).and_then(|n| self.of_mixin(n)).unwrap_or_default();
            match n.strip_prefix('\'').map(|p| self.targ_key(p)) {
                None => note_targ(sym, i, &n),
                Some(Some(key)) => {
                    TARG_NAMES.with(|t| t.borrow_mut().passed.insert((key, format!("{sym}/{i}"))));
                }
                Some(None) => {}
            }
        }
    }

    /// The name of what a generic method that returns its `T` gives.
    fn generic_ret_name(&self, callee: &Expr, args: &[Expr], src: &str) -> Option<String> {
        let (callee, targs) = match strip_parens(callee) {
            Expr::Generic { base, args, .. } => (strip_parens(base), Some(args.as_slice())),
            c => (c, None),
        };
        let (id, name) = match callee {
            Expr::Ident(n) if self.lookup(n.text(src)).is_none() => (self.cur_type?, n.text(src)),
            Expr::Member { base, name, .. } => (self.member_owner(base, src)?, name.text(src)),
            _ => return None,
        };
        if !self.structs.gen_shapes.contains_key(name) {
            return None;
        }
        let MemberName::OwnParam(i) = self.member_fact(id, name, &self.structs.member_names.names)? else { return None };
        self.call_targ_names(name, targs, args, src).get(i).cloned().flatten().filter(|n| !n.is_empty())
    }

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
            let own = self.structs.defs[c.0 as usize].name.split('$').next().unwrap_or("");
            let of = |n: &str| map.get(&format!("{n}.{name}"));
            if let Some(f) = of(own).or_else(|| of(self.owner_name(c))) {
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
            MemberName::Param(i) => match recv? {
                // Of the generic type being lowered.
                Expr::This(_) => {
                    let env = self.structs.monos.iter().find(|(m, _, _)| Some(*m) == self.cur_type).map(|m| &m.2)?;
                    let (n, t) = env.get(i)?;
                    loses(self.structs, *t).then(|| format!("'{n}"))
                }
                recv => self.targs_of_expr(recv, src)?.get(i).cloned().flatten(),
            },
            MemberName::OwnParam(_) => None,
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
            Expr::Member { base, name, .. } => {
                let id = self.member_owner(base, src)?;
                let mut t = self.member_fact(id, name.text(src), facts)?;
                if !matches!(strip_parens(base), Expr::This(_)) && t.iter().flatten().any(|n| n.starts_with('\'')) {
                    // The receiver says what its `T` is.
                    let env = self.structs.monos.iter().find(|(m, _, _)| *m == id).map(|m| &m.2);
                    let of = self.targs_of_expr(base, src).unwrap_or_default();
                    for n in &mut t {
                        if let Some(p) = n.as_deref().and_then(|n| n.strip_prefix('\'')) {
                            let i = env.and_then(|e| e.iter().position(|(q, _)| q == p));
                            *n = i.and_then(|i| of.get(i).cloned()).flatten();
                        }
                    }
                }
                Some(t)
            }
            Expr::Call { callee, .. } => match strip_parens(callee) {
                Expr::Ident(_) | Expr::Member { .. } => self.targs_of_expr(callee, src),
                c @ Expr::Generic { .. } => self.targs_of_expr(c, src),
                _ => None,
            },
            // `new List<E>()`, `scope Span<E>(…)`.
            Expr::Generic { base, args, .. } if matches!(strip_parens(base), Expr::Ident(b) if self.structs.monos.iter().any(|(_, g, _)| g == b.text(src))) => {
                Some(args.iter().map(|a| self.ty_name(a, src)).collect())
            }
            Expr::Prefix { kw: PrefixKw::New | PrefixKw::Scope, operand, .. } => self.targs_of_expr(operand, src),
            Expr::Initializer { base, .. } => self.targs_of_expr(base, src),
            Expr::Cast { ty, .. } => Some(self.ty_targs(ty, src)),
            Expr::Tuple { elems, .. } => Some(elems.iter().map(|e| self.raw_name(e, src)).collect()),
            _ => None,
        }
    }

    /// The name of `e`'s value type where the IR loses it: an int-backed
    /// enum, `uint8`, `char8`, `char16` or `char32`. `None` when it is none of
    /// these or the source does not say.
    fn raw_name(&self, e: &Expr, src: &str) -> Option<String> {
        // `c.ToUpper` of a character is one.
        let m = match strip_parens(e) {
            Expr::Call { callee, args, .. } if args.is_empty() => strip_parens(callee),
            e => e,
        };
        if let Expr::Member { base, name, .. } = m
            && matches!(name.text(src), "ToUpper" | "ToLower")
            && let Some(n) = self.raw_name(base, src)
            && n.starts_with("char")
        {
            return Some(n);
        }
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
            Expr::Cast { ty, .. } => self.ty_name(ty, src),
            Expr::Call { callee, args, .. } if let Some(n) = self.generic_ret_name(callee, args, src) => Some(n),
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
                    return Some(crate::scope::rn(b.text(src)).into_owned());
                }
                match self.member_owner(base, src) {
                    Some(id) => self.member_name_of(id, name.text(src), Some(base), src),
                    None => self.enum_of_expr(e, src),
                }
            }
            Expr::Index { base, .. } => match self.expr_struct_id(base, src) {
                Some(id) if !self.structs.sized_info.contains_key(&id) && !self.is_tuple_struct(id) => self.member_name_of(id, "this", Some(base), src),
                _ => self.targs_of_expr(base, src)?.first().cloned().flatten(),
            },
            Expr::Unary { op: UnOp::Deref, operand, .. } => self.targs_of_expr(operand, src)?.first().cloned().flatten(),
            Expr::Ternary { then, els, .. } => {
                let (a, b) = (self.raw_name(then, src), self.raw_name(els, src));
                match (&a, &b) {
                    (Some(x), Some(y)) if x != y => None,
                    _ => a.or(b),
                }
            }
            // Flags: `a | .B`; arithmetic of `uint8`s stays one.
            Expr::Binary { op, lhs, rhs, .. } => {
                let (a, b) = (self.raw_name(lhs, src), self.raw_name(rhs, src));
                let arith = matches!(op, AstBin::Add | AstBin::Sub | AstBin::Mul | AstBin::Div | AstBin::Mod | AstBin::Shl | AstBin::Shr);
                match op {
                    AstBin::BitOr | AstBin::BitAnd | AstBin::BitXor => a.or(b),
                    // `'z' - 'a'` is a number.
                    AstBin::Sub if a.is_some() && a == b && a.as_ref().is_some_and(|a| a.starts_with("char")) => None,
                    _ if arith => a.or(b),
                    _ => None,
                }
            }
            Expr::Unary { op: UnOp::BitNot, operand, .. } => self.raw_name(operand, src),
            Expr::Tuple { elems, .. } => tuple_name(&elems.iter().map(|e| self.told(self.raw_name(e, src), None)).collect::<Vec<_>>()),
            _ => None,
        }
    }

    /// Local `name` is declared with the type `ty` (a `var`'s initializer:
    /// [`Self::note_init_names`]).
    pub(super) fn note_ty_names(&mut self, name: &str, ty: &AstType, src: &str) {
        if let Some(n) = self.ty_name(ty, src) {
            self.local_names.insert(name.to_string(), n);
        }
        self.local_targs.insert(name.to_string(), self.ty_targs(ty, src));
    }

    /// The local `local` is the `j`th value of the case `case` of `id`. In a
    /// method of a generic enum itself a type parameter is what the users of
    /// that enum call it, where they agree.
    pub(super) fn note_payload_name(&mut self, id: StructId, case: &str, j: usize, local: &str) {
        let Some(d) = self.structs.enum_cases.get(&id).and_then(|cs| cs.iter().find(|(n, _, _)| n == case)).map(|(_, d, _)| *d) else { return };
        let Some(n) = self.structs.case_payload_tys.get(&(id, d)).and_then(|v| v.get(j)).cloned() else { return };
        let n = if n.starts_with('\'') {
            if self.cur_type != Some(id) {
                return;
            }
            self.told(Some(n), None)
        } else {
            Some(n).filter(|n| name_told(n, self.structs))
        };
        if let Some(n) = n {
            self.local_names.insert(local.to_string(), n);
        }
    }

    pub(super) fn note_init_names(&mut self, name: &str, init: &Expr, src: &str) {
        if let Some(n) = self.raw_name(init, src) {
            self.local_names.insert(name.to_string(), n);
        }
        if let Some(t) = self.targs_of_expr(init, src) {
            self.local_targs.insert(name.to_string(), t);
        }
    }

    /// Keep the names of the elements of the tuple `v`, which `e` gave.
    pub(super) fn note_arg_targs(&mut self, v: &Value, t: IrType, e: &Expr, src: &str) {
        if matches!(nullable_inner(self.structs, t), Some(IrType::Struct(id)) if self.is_tuple_struct(id)) {
            if let Some(n) = self.inner_name(e, src) {
                self.arg_boxes.push((v.clone(), n));
            }
            return;
        }
        // N42: a `T` that is a pointer or an array here.
        if t == IrType::Ptr
            && let Some(n) = self.raw_name(e, src)
            && let Some(p) = n.strip_prefix('\'')
            && self.lookup_generic_param(p) == Some(IrType::Ptr)
        {
            let names = self.ptr_names(p);
            match names.first() {
                Some(_) if names.len() > 1 => self.diag_at(e.span(), src, &format!(
                    "`{p}` is one pointer or array here and another elsewhere, which are one type in NewBF's generics: it cannot tell which to show or box"
                )),
                Some(n) if !n.is_empty() => self.arg_boxes.push((v.clone(), n.clone())),
                _ => {}
            }
        }
        if let IrType::Struct(id) = t
            && self.is_tuple_struct(id)
            && let Some(t) = self.targs_of_expr(e, src).filter(|t| !t.is_empty()).or_else(|| {
                // N42: a generic's `T` that stands for a tuple.
                names_in(&self.told(self.raw_name(e, src), Some((e.span(), src)))?)
            })
        {
            self.arg_targs.push((v.clone(), t));
        }
    }

    /// What the elements of the tuple `v` are called, where it is known.
    pub(super) fn said_of_tuple(&self, v: &Value) -> Option<Vec<Option<String>>> {
        let by_targs = self.arg_targs.iter().rev().find(|(a, _)| a == v).map(|(_, t)| t.clone());
        by_targs.or_else(|| names_in(&self.arg_boxes.iter().rev().find(|(a, _)| a == v)?.1))
    }

    /// N42: the tuple `v` goes into a box of the class `key`.
    pub(super) fn note_tuple_box(&self, v: &Value, t: IrType, key: &str) {
        let IrType::Struct(id) = t else { return };
        if !self.is_tuple_struct(id) || !self.structs.defs[id.0 as usize].fields.iter().any(|f| loses(self.structs, f.ty)) {
            return;
        }
        let said = self.said_of_tuple(v).unwrap_or_default();
        let said: Vec<Option<String>> = said.into_iter().map(|n| self.told(n, None)).collect();
        self.structs.tuple_boxes.borrow_mut().entry(key.to_string()).or_default().insert(tuple_name(&said).unwrap_or_default());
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
                let said = self.said_of_tuple(&v).or_else(|| names_in(name.as_deref()?)).unwrap_or_default();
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
                    let n = self.told(said.get(i).cloned().flatten(), None);
                    if let Some(of) = n.as_deref().and_then(names_in) {
                        self.arg_targs.push((fv.clone(), of));
                    }
                    self.append_value_text(fv, ft, n, out, fmt_arg);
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
                        let a = self.fb.field_addr(at.clone(), id, payload_field(self.structs, id, d, j));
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

    /// N40: the loop variable is declared with the type `ty`.
    pub(super) fn note_loop_type(&mut self, name: Span, ty: &AstType, src: &str) {
        self.loop_names.clear();
        self.loop_names.push((name.text(src).to_string(), self.ty_name(ty, src), self.ty_targs(ty, src)));
    }

    /// Keep what is known of the locals for the body of the lambda or local
    /// function `sym`, which is lowered on its own.
    pub(super) fn keep_cap_names(&self, sym: &str) {
        if !self.local_names.is_empty() || !self.local_targs.is_empty() {
            let mut names = (self.local_names.clone(), self.local_targs.clone());
            // The other body has no type parameters.
            names.0 = names.0.into_iter().filter_map(|(k, n)| Some((k, self.told(Some(n), None)?))).collect();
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
