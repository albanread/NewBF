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
const PARAM: i128 = 16;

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
        case(&mut fb, *what, &|fb| fb.global_addr(global.clone()));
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
    for f in &mut fields {
        let mut answers = vec![(OWNER, owner.to_string())];
        if f.field_index == u32::MAX {
            answers.push((STATIC, places[&f.name].clone()));
        }
        answers.extend(type_global(structs, f.ty, names::member_enum(structs, id, &f.name)).map(|g| (TYPE, g)));
        let name = format!("{}$field.{}", structs.prefixes[id.0 as usize], f.name);
        m.add_function(query_fn(&name, &answers, None));
        f.query = Some(name);
    }
    fields
}

fn methods_of(structs: &StructTable, m: &mut Module, id: StructId, owner: &str) -> Vec<MethodMeta> {
    let emitted: HashSet<String> = m.funcs.iter().map(|f| f.name.clone()).collect();
    let mut methods = reflected_methods(structs, id);
    methods.retain(|mm| !mm.name.contains('$'));
    for mm in &mut methods {
        let Some(sig) = structs.methods[id.0 as usize].get(&mm.name).and_then(|v| v.iter().find(|s| s.full_name == mm.symbol))
        else {
            continue;
        };
        let mut answers = vec![(OWNER, owner.to_string())];
        if !sig.is_instance {
            answers.push((STATIC, owner.to_string()));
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
        let call = |fb: &mut FunctionBuilder| call_method(fb, structs, id, &mm.name, sig);
        let callable = known && emitted.contains(&sig.full_name);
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
    methods
}

/// What a type answers: its base class, and its type arguments.
fn type_query(structs: &StructTable, m: &mut Module, id: StructId) -> Option<String> {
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
    if answers.is_empty() {
        return None;
    }
    let name = format!("{}$about", structs.prefixes[i]);
    m.add_function(query_fn(&name, &answers, None));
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
    let own = |f: &str| ["Type.", "FieldInfo.", "MethodInfo.", "ReflectCalls."].iter().any(|p| f.starts_with(p));
    m.funcs.iter().filter(|f| !own(&f.name)).any(|f| {
        f.insts.iter().any(|i| matches!(&i.kind, newbf_ir::InstKind::Call { callee, .. } if asked.contains(callee.name.as_str())))
    })
}

pub(super) fn emit(structs: &StructTable, m: &mut Module) {
    let tables = calls(structs, m, &["GetFields", "GetField", "GetMethods", "GetMethod"]);
    if !tables && !calls(structs, m, &["get_BaseType", "GetGenericArg", "get_IsGenericType", "get_GenericParamCount"]) {
        return;
    }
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
        if wanted.contains(&id) || structs.bases[id.0 as usize].is_some() {
            tm.query = type_query(structs, m, id);
        }
    }
    m.type_meta = metas;
    // The value structs; a type met on the way is only named.
    let mut structs_told: Vec<(StructId, String)> = VALUE_TYPES
        .with(|v| v.borrow().iter().filter_map(|t| Some((t.struct_id?, t.global.clone()))).collect());
    structs_told.retain(|(id, _)| wanted.contains(id) || structs.policies[id.0 as usize].0 != ReflectPolicy::TYPE.0);
    for (id, owner) in structs_told {
        let fields = if wants(id, ReflectPolicy::FIELDS) { fields_of(structs, m, id, &owner) } else { Vec::new() };
        let methods = if wants(id, ReflectPolicy::METHODS) { methods_of(structs, m, id, &owner) } else { Vec::new() };
        let query = type_query(structs, m, id);
        VALUE_TYPES.with(|v| {
            if let Some(t) = v.borrow_mut().iter_mut().find(|t| t.global == owner) {
                (t.fields, t.methods, t.query) = (fields, methods, query);
            }
        });
    }
}
