//! N38: what corlib's `Reflect.bf` asks at run time.
//!
//! A program that names any of it (`GetMethods`, `Variant`, …) gets, for each
//! type it writes in a `typeof` or marks `[Reflect]`, the tables of its fields
//! and methods, and for each of those a function `void* (int32 what, void*
//! self, void** args, void* ret)`: `what` asks for the type that declares it,
//! its own type, a parameter's, or, for a method, its call with the arguments
//! at the addresses `args`. Other programs pay nothing.

use super::*;

/// `ReflectCalls` in Reflect.bf has the same numbers.
const INVOKE: i128 = 0;
const OWNER: i128 = 1;
const TYPE: i128 = 2;
const STATIC: i128 = 3;
const CALLABLE: i128 = 4;
const CREATE: i128 = 5;
const NAME: i128 = 6;
const PUBLIC: i128 = 7;
const PARAM: i128 = 16;
const INTERFACE: i128 = 4096;
/// An answer that begins with it is a text, and no global's name.
const TEXT: char = '\u{1}';
/// And one that begins with this is what that function gives.
const CALL: char = '\u{2}';

/// The global of the `Type` of `ty`, which the source names `named`. `None`
/// for what has none: a pointer, an array, a delegate, an interface.
fn type_global(structs: &StructTable, ty: IrType, named: Option<String>) -> Option<String> {
    match ty {
        IrType::Ref(id) => (matches!(structs.kinds[id.0 as usize], StructKind::Ref) && !is_interface(structs, id))
            .then(|| type_global_name(&structs.prefixes[id.0 as usize])),
        _ => {
            let spec = match named {
                Some(n) if ty.is_int() && structs.enums.contains_key(n.as_str()) => enum_type_spec(structs, &n),
                Some(n) if ty.is_int() && named_type_spec(&n).is_some() => named_type_spec(&n)?,
                _ => value_type_spec(structs, ty)?,
            };
            Some(note_value_type(spec))
        }
    }
}

/// A function that gives the address of `answers[what]`, else null; `invoke`
/// writes the block for `what == 0`.
fn query_fn(name: &str, answers: &[(i128, String)], invoke: Option<&dyn Fn(&mut FunctionBuilder)>) -> Function {
    let ptr = |n: &str| IrParam { name: Some(n.to_string()), ty: IrType::Ptr };
    // `$self` comes first in every `function` value's call; it is null.
    let params = vec![ptr("$self"), IrParam { name: Some("what".to_string()), ty: IrType::I32 }, ptr("self"), ptr("args"), ptr("ret")];
    let mut fb = FunctionBuilder::new(name.to_string(), params, IrType::Ptr);
    let case = |fb: &mut FunctionBuilder, what: i128, body: &dyn Fn(&mut FunctionBuilder) -> Value| {
        let (hit, next) = (fb.create_block("is"), fb.create_block("next"));
        let eq = fb.cmp(CmpPred::Eq, Value::Param(1), Value::int(what, IrType::I32));
        fb.cond_br(eq, hit, next);
        fb.switch_to(hit);
        let v = body(fb);
        fb.ret(Some(v));
        fb.switch_to(next);
    };
    if let Some(invoke) = invoke {
        case(&mut fb, INVOKE, &|fb| {
            invoke(fb);
            Value::Const(Const::Null)
        });
    }
    for (what, global) in answers {
        case(&mut fb, *what, &|fb| match global.strip_prefix(TEXT) {
            Some(text) => Value::str(text.to_string()),
            None => match global.strip_prefix(CALL) {
                Some(f) => fb.call(f, vec![Value::Param(2)], IrType::Ptr),
                None => fb.global_addr(global.clone()),
            },
        });
    }
    fb.ret(Some(Value::Const(Const::Null)));
    fb.finish()
}

/// Calls `sig` with the object and the argument addresses of a query.
fn call_method(fb: &mut FunctionBuilder, structs: &StructTable, owner: StructId, name: &str, sig: &MethodSig) {
    let me = usize::from(sig.is_instance);
    let mut args = Vec::with_capacity(sig.params.len());
    if sig.is_instance {
        args.push(Value::Param(2));
    }
    for (k, &ty) in sig.params[me..].iter().enumerate() {
        let at = fb.elem_addr(Value::Param(3), IrType::Ptr, Value::int(k as i128, IrType::I64));
        let place = fb.load(at, IrType::Ptr);
        // A `ref` gets the argument's own place.
        args.push(if matches!(sig.elems.get(k), Some(Some((0, _)))) { place } else { fb.load(place, ty) });
    }
    let r = match vslot_of(structs, owner, name, sig) {
        Some(slot) if matches!(structs.kinds[owner.0 as usize], StructKind::Ref) => {
            let hdr = fb.load(Value::Param(2), IrType::Ptr);
            let vtbl = fb.vtable_base(hdr);
            let slotp = fb.elem_addr(vtbl, IrType::Ptr, Value::int(slot as i128, IrType::I64));
            let code = fb.load(slotp, IrType::Ptr);
            fb.call_indirect(code, args, sig.ret)
        }
        _ => fb.call(sig.full_name.clone(), args, sig.ret),
    };
    if sig.ret != IrType::Void {
        fb.store(Value::Param(4), r);
    }
}

fn fields_of(structs: &StructTable, m: &mut Module, id: StructId, owner: &str) -> Vec<FieldMeta> {
    let mut fields = reflected_fields(structs, id);
    // N40: the static ones after them, by name; their place is an answer.
    let globals: HashSet<&str> = m.globals.iter().map(|g| g.name.as_str()).collect();
    let mut places: HashMap<String, String> = HashMap::default();
    let mut of = Some(id);
    while let Some(at) = of {
        let prefix = structs.prefixes[at.0 as usize].as_str();
        let mut own: Vec<FieldMeta> = structs
            .statics
            .iter()
            .filter(|(sym, _)| globals.contains(sym.as_str()))
            .filter_map(|(sym, &ty)| Some((sym, sym.strip_prefix(prefix)?, ty)))
            .filter(|(_, n, _)| !n.contains(['.', '$']) && !places.contains_key(*n))
            .map(|(_, n, ty)| FieldMeta { name: n.to_string(), ty, field_index: u32::MAX, query: None })
            .collect();
        own.sort_by(|a, b| a.name.cmp(&b.name));
        places.extend(own.iter().map(|f| (f.name.clone(), format!("{prefix}{}", f.name))));
        fields.extend(own);
        of = structs.bases[at.0 as usize];
    }
    // N43: those of each class as they are written, the static ones among them.
    let chain: Vec<StructId> = std::iter::successors(Some(id), |c| structs.bases[c.0 as usize]).collect();
    let mut seen: Vec<HashSet<String>> = vec![HashSet::default(); chain.len()];
    let mut placed: Vec<(usize, usize, bool, FieldMeta)> = Vec::with_capacity(fields.len());
    for f in fields {
        let of = match f.field_index {
            u32::MAX => chain.iter().position(|c| places[&f.name].strip_prefix(structs.prefixes[c.0 as usize].as_str()) == Some(f.name.as_str())),
            i => chain.iter().position(|c| own_fields_from(structs, *c) <= i as usize),
        }
        .unwrap_or(0);
        seen[of].insert(f.name.clone());
        let at = structs.written.get(&chain[of]).and_then(|w| w.iter().position(|w| w.0 == f.name).map(|i| (i, w[i].1 && !f.name.starts_with("prop__"))));
        let (at, public) = at.unwrap_or((usize::MAX, false));
        placed.push((of, at, public, f));
    }
    placed.sort_by_key(|p| (p.0, p.1));
    let of: Vec<(usize, bool)> = placed.iter().map(|p| (p.0, p.2)).collect();
    let mut fields: Vec<FieldMeta> = placed.into_iter().map(|p| p.3).collect();
    for (f, (of, public)) in fields.iter_mut().zip(of) {
        let owner = if of == 0 { owner.to_string() } else { type_global_name(&structs.prefixes[chain[of].0 as usize]) };
        let mut answers = vec![(OWNER, owner.clone())];
        if public {
            answers.push((PUBLIC, owner));
        }
        if f.field_index == u32::MAX {
            answers.push((STATIC, places[&f.name].clone()));
        }
        answers.extend(type_global(structs, f.ty, names::member_enum(structs, id, &f.name)).map(|g| (TYPE, g)));
        let name = format!("{}$field.{of}.{}", structs.prefixes[id.0 as usize], f.name);
        m.add_function(query_fn(&name, &answers, None));
        f.query = Some(name);
    }
    fields
}

fn methods_of(structs: &StructTable, m: &mut Module, id: StructId, owner: &str) -> Vec<MethodMeta> {
    let emitted: HashSet<String> = m.funcs.iter().map(|f| f.name.clone()).collect();
    // N43: the type's own first, then its base's, those that it overrides too.
    let chain: Vec<StructId> = std::iter::successors(Some(id), |c| structs.bases[c.0 as usize]).collect();
    let mut methods: Vec<(usize, MethodMeta)> = Vec::new();
    for (d, c) in chain.iter().enumerate() {
        let above: HashSet<&str> = chain[d + 1..].iter().flat_map(|c| structs.methods[c.0 as usize].values().flatten()).map(|s| s.full_name.as_str()).collect();
        let own = reflected_methods(structs, *c).into_iter().filter(|mm| !mm.name.contains('$') && !mm.name.starts_with("__newbf") && !above.contains(mm.symbol.as_str()));
        methods.extend(own.map(|mm| (d, mm)));
    }
    for (of, mm) in &mut methods {
        let of = *of;
        let Some(sig) = structs.methods[chain[of].0 as usize].values().flatten().find(|s| s.full_name == mm.symbol) else { continue };
        let owner = if of == 0 { owner.to_string() } else { type_global_name(&structs.prefixes[chain[of].0 as usize]) };
        let mut answers = vec![(OWNER, owner.clone())];
        if !sig.is_instance {
            answers.push((STATIC, owner.clone()));
        }
        let called = mm.name.strip_prefix("get_").or(mm.name.strip_prefix("set_"));
        if structs.written.get(&chain[of]).is_some_and(|w| w.iter().any(|w| w.1 && (w.0 == mm.name || w.0.strip_prefix("prop__").is_some_and(|p| Some(p) == called)))) {
            answers.push((PUBLIC, owner.clone()));
        }
        answers.extend(type_global(structs, sig.ret, names::member_enum(structs, id, &mm.name)).map(|g| (TYPE, g)));
        let mut known = sig.ret == IrType::Void || answers.last().is_some_and(|a| a.0 == TYPE);
        for (k, &ty) in sig.params[usize::from(sig.is_instance)..].iter().enumerate() {
            let ty = match sig.elems.get(k) {
                Some(Some((0, at))) => *at,
                _ => ty,
            };
            match type_global(structs, ty, names::param_named(structs, &sig.full_name, k)) {
                Some(g) => answers.push((PARAM + k as i128, g)),
                None => known = false,
            }
        }
        let name = format!("{}$method", sig.full_name);
        let call = |fb: &mut FunctionBuilder| call_method(fb, structs, chain[of], &mm.name, sig);
        let callable = known && emitted.contains(&sig.full_name);
        if of > 0 && m.funcs.iter().any(|f| f.name == name) {
            mm.query = Some(name);
            continue;
        }
        if callable {
            answers.push((CALLABLE, owner.to_string()));
        }
        let f = query_fn(&name, &answers, callable.then_some(&call));
        if !sig.ins.is_empty() {
            crate::by_addr::note_calls(&f, sig.ins.iter().map(|i| i + usize::from(sig.is_instance)).collect());
        }
        m.add_function(f);
        mm.query = Some(name);
    }
    methods.into_iter().map(|m| m.1).collect()
}

/// N43: the function that makes an object of the class `id` with its
/// constructor without arguments, if it has one or needs none.
fn create_fn(structs: &StructTable, m: &mut Module, emitted: &HashSet<String>, id: StructId) -> Option<String> {
    let i = id.0 as usize;
    if !matches!(structs.kinds[i], StructKind::Ref) || structs.abstracts.contains(&id) {
        return None;
    }
    let ctors = &structs.ctors[i];
    let plain = ctors.iter().find(|c| c.params.len() == 1);
    if plain.is_none() && !ctors.is_empty() || plain.is_some_and(|c| !emitted.contains(&c.full_name)) {
        return None;
    }
    let name = format!("{}$create", structs.prefixes[i]);
    let none = super::MethodMap::default();
    let fb = FunctionBuilder::new(name.clone(), vec![IrParam { name: Some("room".to_string()), ty: IrType::Ptr }], IrType::Ptr);
    let mut lw = Lowerer::new(fb, IrType::Ptr, &none, structs, &[], None, "", &mut m.alloc_sites);
    let p = lw.create_object(id, Value::Param(0));
    lw.ret(Some(p));
    let f = lw.fb.finish();
    m.add_function(f);
    Some(name)
}

/// What the program asks of types, beside their members.
#[derive(Default, Clone, Copy)]
struct Asks {
    names: bool,
    interfaces: bool,
    create: bool,
}

/// What a type answers: its base class, and its type arguments.
fn type_query(structs: &StructTable, m: &mut Module, id: StructId, asks: Asks, emitted: &HashSet<String>) -> Option<String> {
    let i = id.0 as usize;
    let object = structs.object.filter(|o| *o != id && matches!(structs.kinds[i], StructKind::Ref) && !is_interface(structs, id));
    let mut answers = Vec::new();
    if let Some(b) = structs.bases[i].or(object) {
        answers.push((OWNER, type_global_name(&structs.prefixes[b.0 as usize])));
    }
    if let Some((_, _, env)) = structs.monos.iter().find(|(m, _, _)| *m == id) {
        let key = structs.prefixes[i].trim_end_matches('.').to_string();
        for (k, (_, ty)) in env.iter().enumerate() {
            answers.extend(type_global(structs, *ty, names::targ_name(structs, &key, k)).map(|g| (PARAM + k as i128, g)));
        }
    }
    if asks.names {
        answers.push((NAME, format!("{TEXT}{}", full_shown_name(structs, id.0 as usize))));
    }
    if asks.interfaces {
        let mut all: Vec<StructId> = Vec::new();
        let mut of = Some(id);
        while let Some(at) = of {
            all.extend(&structs.iface_bases[at.0 as usize]);
            of = structs.bases[at.0 as usize];
        }
        let mut k = 0;
        while k < all.len() {
            let i = all[k];
            let more: Vec<StructId> = structs.iface_bases[i.0 as usize].iter().copied().filter(|b| !all.contains(b)).collect();
            all.extend(more);
            answers.push((INTERFACE + k as i128, note_value_type(interface_type_spec(structs, i))));
            k += 1;
        }
    }
    let make = if asks.create { create_fn(structs, m, emitted, id) } else { None };
    answers.extend(make.map(|f| (CREATE, format!("{CALL}{f}"))));
    if answers.is_empty() {
        return None;
    }
    let name = format!("{}$about", structs.prefixes[i]);
    let f = query_fn(&name, &answers, None);
    m.add_function(f);
    Some(name)
}

/// Whether the program itself calls one of `Type`'s methods `names` of
/// Reflect.bf: at run time, or (N40) in a `[Comptime]` method, where it was not
/// folded before.
fn calls(structs: &StructTable, m: &Module, names: &[&str]) -> bool {
    let Some(ty) = structs.by_name.get("Type") else { return false };
    let methods = &structs.methods[ty.0 as usize];
    let asked: HashSet<&str> = names
        .iter()
        .filter_map(|n| methods.get(*n))
        .flatten()
        // `GetField(int32)` is the table as it is.
        .filter(|s| s.params.get(1) != Some(&IrType::I32))
        .map(|s| s.full_name.as_str())
        .collect();
    let own = |f: &str| ["Type.", "FieldInfo.", "MethodInfo.", "ReflectCalls.", "FieldsWanted.", "MethodsWanted."].iter().any(|p| f.starts_with(p));
    m.funcs.iter().filter(|f| !own(&f.name)).any(|f| {
        f.insts.iter().any(|i| matches!(&i.kind, newbf_ir::InstKind::Call { callee, .. } if asked.contains(callee.name.as_str())))
    })
}

pub(super) fn emit(structs: &StructTable, m: &mut Module) {
    let tables = calls(structs, m, &["GetFields", "GetField", "GetMethods", "GetMethod"]);
    let asks = Asks {
        names: calls(structs, m, &["GetFullName"]),
        interfaces: calls(structs, m, &["ImplementsInterface"]),
        create: calls(structs, m, &["CreateObject"]),
    };
    let more = asks.names || asks.interfaces || asks.create;
    let bases = ["get_BaseType", "IsSubtypeOf", "GetGenericArg", "get_IsGenericType", "get_GenericParamCount"];
    if !tables && !more && !calls(structs, m, &bases) {
        return;
    }
    let emitted: HashSet<String> = if asks.create { m.funcs.iter().map(|f| f.name.clone()).collect() } else { HashSet::default() };
    let wanted = structs.reflected.borrow().clone();
    let wants = |id: StructId, bit: ReflectPolicy| tables && (wanted.contains(&id) || structs.policies[id.0 as usize].has(bit));
    let mut metas = std::mem::take(&mut m.type_meta);
    for tm in &mut metas {
        let id = tm.struct_id;
        let owner = type_global_name(&structs.prefixes[id.0 as usize]);
        if wants(id, ReflectPolicy::FIELDS) {
            tm.policy = ReflectPolicy(tm.policy.0 | ReflectPolicy::FIELDS.0);
            tm.fields = fields_of(structs, m, id, &owner);
        }
        if wants(id, ReflectPolicy::METHODS) {
            tm.policy = ReflectPolicy(tm.policy.0 | ReflectPolicy::METHODS.0);
            tm.methods = methods_of(structs, m, id, &owner);
        }
        // Every derived class tells its base: an object may be one.
        if more || wanted.contains(&id) || structs.bases[id.0 as usize].is_some() {
            tm.query = type_query(structs, m, id, asks, &emitted);
        }
    }
    m.type_meta = metas;
    // The value structs; a type met on the way is only named.
    let mut structs_told: Vec<(StructId, String)> = VALUE_TYPES
        .with(|v| v.borrow().iter().filter_map(|t| Some((t.struct_id?, t.global.clone()))).collect());
    structs_told.retain(|(id, _)| more || wanted.contains(id) || structs.policies[id.0 as usize].0 != ReflectPolicy::TYPE.0);
    for (id, owner) in structs_told {
        let fields = if wants(id, ReflectPolicy::FIELDS) { fields_of(structs, m, id, &owner) } else { Vec::new() };
        let methods = if wants(id, ReflectPolicy::METHODS) { methods_of(structs, m, id, &owner) } else { Vec::new() };
        let query = type_query(structs, m, id, asks, &emitted);
        VALUE_TYPES.with(|v| {
            if let Some(t) = v.borrow_mut().iter_mut().find(|t| t.global == owner) {
                (t.fields, t.methods, t.query) = (fields, methods, query);
            }
        });
    }
}
