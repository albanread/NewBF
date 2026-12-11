//! AST → typed-SSA-IR lowering for the **primitive kernel**.
//!
//! This is the thin end-to-end slice (SPRINTS.md Sprint 06b): it lowers
//! method bodies over primitive types — integer/float arithmetic, locals,
//! `if`/`while`, `return`, and direct calls — into [`newbf_ir`]. Everything
//! richer (generics, member access, `new`/`scope`, pattern matching, …) is
//! **skipped without panicking** (an unsupported expression yields `undef`,
//! an unsupported statement is a no-op), so the lowering runs over the whole
//! corpus without crashing while producing correct IR for the kernel subset.
//!
//! Bodies live only in the AST at this phase (sema's def graph records
//! shapes, not statement trees — body elaboration is Sprint 12+), so the
//! lowerer walks the AST for bodies and does a small bottom-up type
//! propagation in lieu of a full type checker. Reference for the eventual
//! full lowering: `E:\beef\IDEHelper\Compiler\BfIRCodeGen.cpp`.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use newbf_ir::{
    AllocSite, AttrMeta, BinOp as IrBin, BlockId, CastKind, CmpPred, Const, EmitJob, FieldDef,
    FieldMeta, Function, FunctionBuilder, GlobalDef, IrType, MethodMeta, Module, Param as IrParam,
    ReflectPolicy, StructDef, StructId, TypeMeta, Value, VtableDef,
};
use newbf_lexer::{FileId, Span};
use newbf_parser::{
    AccessorKind, AssignOp, Attribute, BinOp as AstBin, CompUnit, Expr, GenericParam, InterpPart,
    Item, Member, MethodBody, Modifier, Param as AstParam, ParamModifier, PrefixKw, Stmt, SwitchArm,
    Type as AstType, TypeDecl, TypeKind, UnOp, parse_file,
};

use crate::Program;
use crate::build::SourceFile;

/// Whether a registered type is a value `struct` (inline aggregate), a `class`
/// (heap object referenced by pointer), or an `interface` (a nominal,
/// pointer-like type with no layout — no `$header`, no fields; never `new`'d).
/// An interface-typed value is an `IrType::Ref(iface_id)`: a plain pointer to
/// *some* object body, carrying the interface's nominal id at the sema level
/// (see itables.md §4).
#[derive(Clone, Copy)]
enum StructKind {
    Value,
    Ref,
    Interface,
}

/// The shape of a heap allocation, used by [`Lowerer::heap_alloc`] to pick the
/// `type_id` it passes to `newbf_alloc` (memory-safety.md §A2). The guard uses
/// the shape (via `type_id`) for per-kind reporting; the alloc *return* is
/// always the allocation base (malloc-like) regardless of kind.
///   * `Object(id)` — a `new T()` class instance (incl. String): `type_id =
///     id.0`. The user pointer the program holds *is* the base.
///   * `Array { header_bytes }` — a length-prefixed array block: `type_id = -1`.
///     The program stores the length in the first `header_bytes` and holds
///     `base + header_bytes` as its elements pointer; **`delete` reconstructs
///     `base = elements − header_bytes` and frees the base** (the pointer
///     `newbf_alloc` returned), which is required in Thunk mode (CRT free) and
///     matches the MS-T1 ledger key (the alloc base).
///   * `Raw` — a closure-environment block (capturing lambda): `type_id = -1`.
#[derive(Clone, Copy)]
enum AllocKind {
    Object(StructId),
    Array { header_bytes: u32 },
    Raw,
}

/// One `scope`-allocated instance tracked for automatic dtor+free at frame exit
/// (MS-T4). Each `scope` alloc is recorded in **exactly one** of these variants
/// — never both — so it is freed *exactly once* on every exit edge (the Stomp
/// guard on the run-corpus is the live exactly-once detector: a double-free
/// aborts, a use-after-free faults).
#[derive(Clone)]
enum ScopeAlloc {
    /// The alloc **dominates** the frame's exit (it ran at statement level in the
    /// frame's entry block, so it executes on every path through the frame). The
    /// `Value` is the object pointer itself; cleanup frees it directly.
    /// `bind_slot` is the storage slot of the local this `scope` value was bound
    /// to (if a simple `T x = scope T();` local), used by `lower_delete` to
    /// de-register an explicit `delete x` so the frame doesn't free it twice.
    Direct {
        val: Value,
        id: StructId,
        bind_slot: Option<Value>,
    },
    /// The alloc does **not** dominate the frame exit (it ran inside an `if`
    /// branch / nested sub-expression). `slot` is an entry-block alloca,
    /// null-initialized in the entry block; the allocating branch stores the
    /// object pointer into it. Cleanup loads the slot and frees only if non-null,
    /// so the not-taken path neither leaks nor double-frees, and the original SSA
    /// `new` value never crosses a block edge (R9: SSA dominance is satisfied by
    /// the entry-block slot + the loaded ptr-or-null, the only cross-block values).
    /// `bind_slot` is as for `Direct`; an explicit `delete x` stores null into
    /// `slot` so the null-guarded frame cleanup then frees nothing.
    Slot {
        slot: Value,
        id: StructId,
        bind_slot: Option<Value>,
    },
    /// IT-T1: a `foreach`-enumerator `Dispose()` cleanup hook. NOT a heap free —
    /// it emits a direct call to the enumerator's `Dispose` method passing the
    /// enumerator's `this` pointer, so the protocol's `Dispose()` runs exactly
    /// once on EVERY loop-exit edge (normal fall-off, `break`, `return`) via the
    /// same `free_*scopes*` machinery that gives `scope` locals their
    /// exactly-once cleanup. `this_ptr` is the address-as-`this`: for a
    /// value-struct enumerator it is the `e_slot` alloca address (so MoveNext's
    /// state is what Dispose sees — R6); for a `Ref` enumerator it is a slot
    /// holding the heap body pointer, loaded when `via_load` is set. `full_name`
    /// is the resolved `Dispose` symbol. This variant carries no `bind_slot` (a
    /// `foreach` enumerator is never an explicit-`delete` local) and is never
    /// produced by the `scope T()` path, so the `delete`-deregister sites skip it.
    DisposeHook {
        this_ptr: Value,
        full_name: String,
        via_load: bool,
    },
    /// N5: a value-struct LOCAL whose type has a `~this()` (or holds fields
    /// that need destroying, R-DE4). `addr` is the local's stack slot; cleanup
    /// calls the struct's destructor on it, then destroys its fields — no free.
    /// A local declaration is a statement of its block, so it dominates every
    /// later exit edge of that frame (no slot/null-guard needed); an exit edge
    /// taken before the declaration ran never sees the entry (frames are
    /// filled as lowering proceeds).
    StructDtor { addr: Value, id: StructId },
    /// N14: a `scope` lambda's closure env. `slot` is an entry-block
    /// null-initialized alloca holding the env pointer; cleanup frees it when
    /// non-null (no destructor: an env holds only captured words).
    RawSlot { slot: Value, bind_slot: Option<Value> },
}

/// N14: the first word of every closure env. A `$Func`'s `target` is either
/// a closure env (which the delegate owns) or a bound method's object (which
/// it does not); `delete` frees the target only when it starts with this
/// word. A class object starts with its (even) ClassVData pointer, so it can
/// never match this odd value.
const CLOSURE_ENV_MAGIC: i128 = 0x4E42_4643_4C4F_5355;

fn struct_kind(td: &TypeDecl) -> Option<StructKind> {
    let _sg = crate::scope::enter_decl(td);
    match td.kind {
        TypeKind::Struct => Some(StructKind::Value),
        TypeKind::Class => Some(StructKind::Ref),
        TypeKind::Interface => Some(StructKind::Interface),
        _ => None, // enum / extension — not yet
    }
}

/// Type layouts collected before lowering: simple-name → id, the per-id kind
/// (value vs reference), and field lists (mirrored into [`Module::structs`] for
/// the backend). Two passes so a field whose type is another registered type
/// resolves.
/// N12: a method of a plain int-backed enum, emitted as `$enum.{Enum}.{name}`
/// with `this` an `int32` (or, for a `mut` method, a pointer to one).
#[derive(Clone)]
struct EnumMethod {
    name: String,
    sym: String,
    is_static: bool,
    is_mut: bool,
    ret: IrType,
    params: Vec<IrType>,
}

#[derive(Default)]
struct StructTable {
    /// N12: methods of plain int-backed enums, by enum simple name.
    enum_methods: crate::scope::NameMap<Vec<EnumMethod>>,
    /// The well-known `$Func` value-struct id (`{ code: Ptr, target: Ptr }`),
    /// registered FIRST in [`StructTable::build`] so it is genuinely
    /// `StructId(0)`. A function value in a *closure-carrying* position (param /
    /// local / return) lowers to `Struct(func_struct)` via [`lower_value_ty`];
    /// C-ABI function-pointer positions (fields/casts/externs) stay bare `Ptr`.
    /// NOTE on the default-id hazard: `StructTable` derives `Default`, so an
    /// unset `func_struct` would silently be `StructId(0)`. Registering `$Func`
    /// first makes `StructId(0)` genuinely `$Func`; `build` asserts this.
    func_struct: StructId,
    by_name: crate::scope::NameMap<StructId>,
    kinds: Vec<StructKind>,
    defs: Vec<StructDef>,
    /// Per-id mangled-name prefix (`"C."` / `"Outer.Inner."`) — matches the
    /// prefix `lower_type` builds, so ctor/dtor symbol names line up.
    prefixes: Vec<String>,
    /// Per-id constructor signatures (`this` + explicit params), one per
    /// distinct arity (overloaded by argument count), and the destructor
    /// symbol, for wiring `new`/`delete`.
    ctors: Vec<Vec<MethodSig>>,
    /// N9: each constructor declaration (owner, file, offset) → its symbol, so
    /// a re-registered declaration is not added twice and its definition
    /// lowers under the symbol its callers use.
    ctor_decls: HashMap<(StructId, u32, u32), String>,
    dtors: Vec<Option<String>>,
    /// Per-id method table (name → signature, this-aware), for resolving
    /// `obj.Method()` and same-type bare calls. First declaration wins.
    /// Per-id method table, keyed by name → all same-name overloads. Resolution
    /// picks among them by argument type (see [`pick_overload`]).
    methods: Vec<HashMap<String, Vec<MethodSig>>>,
    /// N11: extension methods (`static R M(this T self, …)` / `this ref T`),
    /// by name: (signature, the receiver's value type, whether it is by ref).
    ext_methods: HashMap<String, Vec<(MethodSig, IrType, bool)>>,
    /// Per-id, per-field pointer element type (parallel to `defs[id].fields`):
    /// `Some` for a `T*` field, so `obj.field[i]` knows the element.
    field_elems: Vec<Vec<Option<IrType>>>,
    /// Per-id base class (the first class in a type's base list), for single
    /// inheritance: `apply_inheritance` composes the base's fields/methods into
    /// the derived. `None` for roots and value structs.
    bases: Vec<Option<StructId>>,
    /// Per-id `virtual`/`override` methods declared *in this type*, as
    /// `(name, impl symbol)` in declaration order — the input to vtable layout.
    virtuals: Vec<Vec<(String, String)>>,
    /// Per-id composed vtable: method name → slot index (consistent across a
    /// base and its derived). A virtual call indexes the receiver's vtable here.
    vslots: Vec<HashMap<String, usize>>,
    /// Per-id composed vtable: slot → implementing symbol. Emitted as the
    /// class's vtable global; non-empty only for classes with virtual methods.
    vimpls: Vec<Vec<String>>,
    // --- itables (dynamic interface dispatch, itables.md §4) ---
    // The HashMaps default-construct via `#[derive(Default)]`; the per-id Vec
    // fields (`iface_bases`/`imethods`/`idefaults`) are pushed in lockstep at
    // every id-minting site (register_func_struct/register_mono/
    // register_type_struct + the payload-enum site). Populated by IT-T2/T3;
    // declared (and kept in lockstep) here in IT-T1.
    /// Per class id: the interfaces it implements, transitively flattened and
    /// dedup'd, deterministic order. Empty for value structs and interfaces.
    /// Populated in IT-T2 (`collect_iface_bases`); read in IT-T3 (`apply_itables`).
    iface_bases: Vec<Vec<StructId>>,
    /// Per interface id: its instance, NON-GENERIC method slot signature,
    /// (name, sig) in declaration order (base-interface methods first). Drives
    /// slot layout and the method->index lookup at dispatch. Populated in IT-T2
    /// (`fill_iface_members`); read in IT-T3 (`apply_itables`).
    imethods: Vec<Vec<(String, MethodSig)>>,
    /// Per interface id: a default-body symbol per slot (`Some` for a default
    /// interface method, `None` for an abstract one), parallel to `imethods`.
    /// Populated in IT-T2; read in IT-T3 (`apply_itables`, resolution step 3).
    idefaults: Vec<Vec<Option<String>>>,
    /// Explicit interface implementations: (class id, iface id, method name)
    /// -> the impl MethodSig. Consulted by `apply_itables` before the implicit
    /// same-name `pick_overload`. Filled from `Member::Method.explicit_iface`
    /// in IT-T2; read in IT-T3.
    explicit_impls: HashMap<(StructId, StructId, String), MethodSig>,
    /// Global per-interface vtable slot base: interface id -> first vtable slot
    /// every implementer reserves for it. Stable across all implementers.
    /// Computed in IT-T3 (`apply_itables`).
    iface_slot_base: HashMap<StructId, usize>,
    /// Monomorphized generic instantiations to lower: `(mono id, generic type
    /// name, type-parameter env)`. `lower_program` re-finds each generic decl by
    /// name and lowers its methods at the mono id/prefix with the env.
    monos: Vec<MonoRecord>,
    /// Generic-method monomorphs: composite key `(owner, name, type_codes)` ->
    /// lowered signature, so a call site `Identity<int>(x)` resolves to a direct
    /// call. Keyed by the triple (not the mangled string) so two owners can't
    /// alias; in GM-A1 `owner` is always `None`.
    gen_method_sigs: HashMap<GenMKey, MethodSig>,
    /// One `GenMethodMono` per generic-method instantiation, so lowering
    /// re-finds the decl and emits its body.
    gen_method_monos: Vec<GenMethodMono>,
    /// Int-backed enums: enum name -> (case name -> value). An enum type lowers to
    /// `int32`; `Enum.Case` is the constant. Only enums whose cases ALL lack a
    /// payload land here; a payload-bearing enum is a tagged-union struct instead.
    enums: crate::scope::NameMap<HashMap<String, i64>>,
    /// N8: member name (method / field / property) → the int-backed enum its
    /// type names, across every user type; `None` when same-named members
    /// disagree (the name then gives no hint).
    member_enums: HashMap<String, Option<String>>,
    /// N9: the same keys → the int-backed enums named among the generic
    /// arguments of the member's type (`Result<int32, MyErr> Get()` →
    /// `[MyErr]`), so a payload binding `case .Err(let e)` can resolve `.Case`.
    member_arg_enums: HashMap<String, Option<Vec<String>>>,
    /// N8: per generic-method name, each declaration's inference shape (see
    /// [`GenShape`]) — so `Max(a, b)` infers `T` from its arguments.
    gen_shapes: HashMap<String, Vec<GenShape>>,
    /// N8: field name → the `(ret, params)` of its `function R(P)` type, for
    /// every user field (instance or static) of function type; `None` when
    /// same-named function fields disagree. Lets `o.mOp(a, b)` call through it.
    field_fn_sigs: HashMap<String, Option<(IrType, Vec<IrType>)>>,
    /// N8: `Type.field` → whether that field is a `T[]` array (so `delete
    /// obj.mItems` frees the block from its length header).
    array_fields: HashMap<String, bool>,
    /// Payload (tagged-union) enums — `enum Opt { Some(int32), None }`: the enum
    /// name -> the value-struct id backing it (`{$disc:i32, $p0, $p1, …}`). The
    /// enum type lowers to `Struct(id)`; a case constructs/matches that struct.
    payload_enums: crate::scope::NameMap<StructId>,
    /// Per payload-enum struct id: its cases in declaration order, each
    /// `(case name, discriminant, that case's payload field types)`. Drives
    /// construction (store disc + payload) and `match` (test disc, bind payload).
    enum_cases: HashMap<StructId, Vec<(String, i64, Vec<IrType>)>>,
    /// N13: per (payload enum, discriminant), each payload's declared type
    /// name, so a bare `.A` payload argument resolves against its enum.
    case_payload_tys: HashMap<(StructId, i64), Vec<String>>,
    /// N13: per method symbol, each explicit parameter's declared type text,
    /// so a bare `.A` argument resolves against an int-backed enum parameter.
    param_enum_tys: HashMap<String, Vec<String>>,
    /// `static` fields → a mutable global. Key is the global symbol
    /// `{prefix}{field}` (e.g. "Counter.Total"); value is its IR type.
    statics: HashMap<String, IrType>,
    /// N9: a pointer/array static's element type (`static P[] sArr` → `P`), so
    /// `sArr[1].y = 42` has a place.
    static_elems: HashMap<String, IrType>,
    /// N9: the statics declared `T[]` (so `delete sArr` frees the array).
    static_arrays: HashSet<String>,
    /// N4/DE-T1: named concrete (arity-0) delegate types → `(ret, params)`. A
    /// delegate-typed param/local/return lowers to `$Func` and is callable.
    delegate_sigs: HashMap<String, (IrType, Vec<IrType>)>,
    /// N6: generic delegate templates `delegate R Name<T…>(…)`, keyed by
    /// `(name, arity)`: the signature lowered with each type parameter bound
    /// to a placeholder ([`delegate_tparam`]). An instantiation `Func<int32,
    /// bool>` substitutes the placeholders ([`delegate_sig_of_env`]); since
    /// every delegate is the one `$Func` layout, the monomorph IS its sig.
    gen_delegate_sigs: HashMap<(String, usize), (IrType, Vec<IrType>)>,
    /// N4: `static` field symbol → its constant initializer (the global's).
    static_inits: HashMap<String, Const>,
    /// N4/DE-T2: `event` members: (declaring type, name) → the delegate's
    /// `(ret, params)`. The backing field has the corlib `Multicast` type.
    events: HashMap<(StructId, String), (IrType, Vec<IrType>)>,
    /// Anonymous lambdas: the lambda expression's span → the free-function
    /// symbol it was emitted as. `lower_program` collects + emits each
    /// `function R() f = () => …` lambda; `Expr::Lambda` lowers to its address.
    lambda_names: HashMap<Span, String>,
    /// N15: lambdas (`scope => obj.M`) lowered as method references instead;
    /// they are not emitted.
    method_ref_lambdas: RefCell<HashSet<String>>,
    /// Closure captures per lambda symbol (`$lambdaN`): the outer locals a lambda
    /// body references, as `(name, type)` in environment order. Filled at the
    /// lambda-creation site (where the enclosing scope is live) via interior
    /// mutability, and read back when the lambda body is emitted. Empty (or
    /// absent) ⇒ a non-capturing lambda (a bare function pointer).
    lambda_captures: RefCell<HashMap<String, Vec<(String, IrType)>>>,
    /// N14: a local function's captured enclosing locals (by reference), by
    /// its `$localfn{N}` symbol. Its hidden first param `$env` points at an
    /// array holding each capture's address, in this order.
    local_fn_caps: RefCell<HashMap<String, Vec<(String, IrType)>>>,
    /// N13: lambdas written `[&] …`: their env holds each capture's address,
    /// so the body reads and writes the enclosing local itself.
    lambda_by_ref: RefCell<HashSet<String>>,
    /// N13: per lambda, the element type of each `ref`/`out` parameter (from
    /// the delegate type it was assigned to); such a param is the address.
    lambda_ref_params: RefCell<HashMap<String, Vec<Option<IrType>>>>,
    /// N7: the type whose method body holds each `$lambdaN`, so the lambda's
    /// body resolves that type's bare statics (`(v) => { sSeen += v; }`).
    lambda_owner: HashMap<String, String>,
    /// FV-T6b: resolved inner signature `(ret, ptys)` for each INLINE-arg lambda
    /// symbol (`$lambdaN`). An inline lambda (`xs.Map<int32>(x => x*10)`) has no
    /// declared `function`-typed local to supply its param types; they come from
    /// the callee parameter resolved at the call site. Filled via interior
    /// mutability when the call is lowered (the param sig is known then), and read
    /// back in `lower_program`'s emit pass to bind the lambda body's params at the
    /// right IR types. Absent ⇒ the lambda was never reached as a typed call arg
    /// (it emits with no params — a degenerate but well-typed body).
    inline_lambda_sigs: RefCell<HashMap<String, (IrType, Vec<IrType>)>>,
    /// Anonymous tuple types → the synthetic value-struct id backing each
    /// distinct shape, keyed by element `type_codes` (so `(int32, int32)`
    /// everywhere is one struct, fields named "0", "1", …). A pre-pass over
    /// type positions registers them; `lower_ty_env` resolves a `Tuple` here.
    tuples: HashMap<String, StructId>,
    /// N11: fixed-size arrays `T[N]`: (element type codes, N) → a synthesized
    /// value struct of N fields of `T`, and back (element type, N).
    sized: HashMap<(String, u64), StructId>,
    sized_info: HashMap<StructId, (IrType, u64)>,
    /// N11: value structs over a primitive (`struct X : int32`) → that type.
    prim_backed: HashMap<StructId, IrType>,
    /// Local (nested) functions: the declaration's name span → its emitted free-
    /// function symbol. A pre-pass assigns each `$localfn{N}`; the body lowers it
    /// and a same-method call resolves the name to a direct call.
    local_fn_syms: HashMap<Span, String>,
    /// FV-T4: static method-ref thunks to emit. A `Type.M` value reference is
    /// wrapped by a `$mref$<full>($self /*ignored*/, P…){ return <full>(P…); }`
    /// thunk so it fits the uniform `code(target, args…)` convention (the real
    /// `<full>` has no `$self` param). Keyed by full method symbol (the thunk's
    /// callee) to de-dup; the value is `(thunk symbol, full method symbol, ret,
    /// param types)`. Filled via interior mutability at the reference site (where
    /// only `&StructTable` is held) and drained in the emit pass.
    method_ref_thunks: RefCell<HashMap<String, MethodRefThunk>>,
    /// Per-type field default initializers (`int32 v = 9;`) that are *constant*
    /// literals, keyed by struct id → list of (field name, constant). Applied at
    /// construction (before the constructor body) by name, so they survive
    /// inheritance's field reindexing. Non-constant inits (calls/`new`) aren't
    /// captured yet.
    field_inits: HashMap<StructId, Vec<(String, Const)>>,
    /// N8: instance fields whose initializer is NOT a constant (`int32[] a =
    /// new int32[3];`), per type: lowered into a per-type `{prefix}$finit(this)`
    /// that construction calls after the constant defaults (they used to be
    /// silently dropped, leaving the field zero/null).
    field_init_dyn: HashMap<StructId, Vec<String>>,
    /// N9: the same for each `extension` of a type: (symbol suffix keyed by the
    /// extension's name span, field names). Each extension lowers its own
    /// `{prefix}{suffix}(this)`, called after the primary `$finit`.
    field_init_ext: HashMap<StructId, Vec<(String, Vec<String>)>>,
    /// MX-T2: mixin definitions, keyed by mixin NAME → its overloads (by arity in
    /// v1) (mixins.md §3.2). A `Member::Mixin` records `owner = Some(id)`; a
    /// `Stmt::MixinDecl` (local mixin) records `owner = None`. Generic mixins are
    /// collected too (with `generic_params` non-empty) so the MX-T3 expansion gate
    /// can defer them. Populated by [`collect_mixins`]; READ by MX-T3 (expansion).
    mixins: HashMap<String, Vec<MixinDef>>,
    /// MX-T2: owned per-file source strings, indexed by `MixinDef.src_file` (NOT
    /// by `FileId`, which is sparse — prelude files use `FileId(10_000+i)`). This
    /// is the cross-src resolution (mixins.md §1.1/§3.2): a mixin is spliced at its
    /// CALL site but its body's spans resolve against the DECLARING file's source.
    /// Owning the strings keeps the StructTable's no-lifetime invariant. Populated
    /// in [`StructTable::build`] (one copy per file, in file-slice order); READ by
    /// MX-T3 (which slices the body's spans against `srcs[def.src_file]`).
    srcs: Vec<String>,
    /// RF-T3: the per-id reflection **strip policy**, parallel to `defs`. Computed
    /// from each type's `[Reflect(flags)]` / `[AlwaysInclude]` attributes (the
    /// module default for an un-annotated type) by [`reflect_policy`] at the
    /// id-minting site, and read in `lower_program` when populating
    /// `Module::type_meta` (which metadata tables a type emits). Synthetic ids
    /// (`$Func`, tuples, monos, enums) default to [`ReflectPolicy::TYPE`] — the
    /// always-on minimum (name+id+size, no fields/methods), since they carry no
    /// user attributes.
    policies: Vec<ReflectPolicy>,
    /// CA-T1: the per-id RAW custom-attribute data, parallel to `defs`/`policies`
    /// (one `Vec<AttrDataRaw>` per minted struct id; empty for synthetic ids).
    /// Each entry records a type's `[MyAttr(args)]` attributes as their simple
    /// (last-path-segment) name + const-folded primitive/string ctor args
    /// (custom-attributes.md §3.2 Seam 1/2). The simple-names are UNRESOLVED here
    /// (the backing attribute class may be declared *after* the annotated type, so
    /// `by_name` is incomplete at collection time); CA-T3 resolves each name → a
    /// dense `attr_type_id` and folds it into `TypeMeta.attributes`. Collected at
    /// the id-minting sites in LOCKSTEP with `policies` (empty at the synthetic
    /// minters, the collected vec at `register_type_struct` inside the dedup
    /// guard). Behavior-preserving in CA-T1: COLLECTED but never read by lowering.
    type_attr_data: Vec<Vec<AttrDataRaw>>,
}

/// CA-T1: a collected custom-attribute, raw (pre-resolution) — owned data only,
/// so the `StructTable`'s no-lifetime invariant holds. Records an attribute's
/// `simple_name` (its last path segment, e.g. `MyAttr` / `Reflect`) and its
/// const-folded constructor `args` (Int/Bool/Char/Str folded via
/// [`attr_arg_const`]; non-foldable args are best-effort dropped, §3.2). CA-T3
/// resolves `simple_name` → the attribute class's dense `attr_type_id` and folds
/// this into `newbf_ir::AttrMeta`.
//
// CA-T3 consumes both fields (resolve `name` + reuse `args`). Until then the
// raw data is collected but unread by lowering, so the fields are dead in the
// non-test build; the CA-T1 unit test reads them. Allow dead_code (cited to
// CA-T3) rather than prematurely `pub`-ing private collection state — mirrors
// MX-T2's not-yet-consumed `MixinDef` (`:307`).
#[allow(dead_code)]
#[derive(Clone, Debug, PartialEq)]
struct AttrDataRaw {
    /// The attribute's simple (last-path-segment) name, e.g. `MyAttr`, `Reflect`.
    name: String,
    /// The const-folded ctor args (Int/Bool/Char → `Const::Int`, Str →
    /// `Const::Str`); non-foldable args (Float/Null/non-literal) are dropped.
    args: Vec<Const>,
}

/// MX-T2: a collected mixin declaration — owned data only (no lifetime), so the
/// StructTable's no-lifetime invariant holds. Clones the body (`MethodBody`) and
/// param types (`AstType`) in; records the declaring file as an INDEX into
/// [`StructTable::srcs`] (mixins.md §3.2). Collection only — MX-T3 reads this to
/// splice; nothing here is expanded yet.
//
// MX-T3 consumes every field (resolve/gate/splice). Until then the registry is
// populated but unread by lowering, so the fields are dead in the non-test
// build; the MX-T2 unit test reads them. Allow dead_code (cited to MX-T3) rather
// than prematurely `pub`-ing private collection state.
#[allow(dead_code)]
#[derive(Clone)]
struct MixinDef {
    /// The mixin's simple name (the registry is keyed by this; stored here too so
    /// a `Vec<MixinDef>` value is self-describing).
    name: String,
    /// The declaring type's id for a member mixin (`Member::Mixin`); `None` for a
    /// free/local mixin (`Stmt::MixinDecl`).
    owner: Option<StructId>,
    /// Generic type-parameter names (`mixin M<T>`). v1: collected; the MX-T3 gate
    /// refuses to expand when this is non-empty.
    generic_params: Vec<String>,
    /// The mixin's parameters (name, kind, optional declared type) — owned clones.
    params: Vec<MixinParam>,
    /// The mixin body — an owned clone of the `MethodBody` (block or `=> expr`).
    body: MethodBody,
    /// Index into [`StructTable::srcs`] of the file that DECLARED this mixin, so
    /// MX-T3 can slice the body's spans against the right source.
    src_file: usize,
    /// Set during collection if the body contains a lambda or a local function —
    /// a GATED shape for MX-T3 (mixins.md §3.8/§6); expansion refuses it.
    has_lambda_or_localfn: bool,
    /// Set during collection if the body's trailing yielded expression is a place
    /// (`ref …`) — the lvalue-yield GATED shape for MX-T3 (mixins.md §3.8).
    yields_place: bool,
}

/// MX-T2: a mixin parameter — owned (cloned declared type, if any).
// MX-T3 reads these to bind args at the splice; unread by lowering until then.
#[allow(dead_code)]
#[derive(Clone)]
struct MixinParam {
    name: String,
    kind: MixinParamKind,
    /// The declared parameter type, cloned from the AST. `None` for a `var` param
    /// (`MixinParamKind::VarInfer`), whose type is inferred at the call site.
    ty: Option<AstType>,
}

/// MX-T2: the nature of a mixin parameter (mixins.md §3.2/§3.3). v1 (MX-T3) will
/// support `ByValue` + a limited `VarInfer`; `ByRef`/`Out` are gated.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum MixinParamKind {
    /// An ordinary value parameter (declared type, no modifier).
    ByValue,
    /// A `ref` parameter.
    ByRef,
    /// A `var`-inferred parameter (`mixin M(var x)`): no declared type; the type
    /// is inferred from the call-site argument.
    VarInfer,
    /// An `out` parameter (write-back).
    Out,
}

/// A monomorphization to lower: `(mono id, generic type name, type-param env)`.
type MonoRecord = (StructId, String, Vec<(String, IrType)>);

/// A method-ref thunk to emit, absorbing the uniform `code(target, args…)`
/// convention's hidden leading `$self` (param 0):
///   - **static** (FV-T4): `$mref$<full>($self /*ignored*/, P…){ return <full>(P…); }`
///     — drops `$self` and tail-calls the static `<full>(P…)`. `target = null`.
///   - **bound** (FV-T5): `$mrefb$<full>($self, P…){ return ((T)$self).M(P…); }`
///     — forwards `$self` as the receiver `this` (the instance method's leading
///     parameter) and tail-calls `<full>($self, P…)`. `target = receiver body
///     pointer`. Class receivers only (a class `this` is a body `Ptr`, ABI-
///     identical to the `$self` `Ptr` the convention passes — no cast needed in
///     opaque-pointer IR; Risk 7.9 — value-struct/`mut`/`ref` receivers are
///     declined at the reference site, never reaching here).
#[derive(Clone)]
struct MethodRefThunk {
    /// The thunk's own symbol (`$mref$<full>` static, `$mrefb$<full>` bound) —
    /// the value (`code`) returned by the ref.
    thunk_sym: String,
    /// The wrapped method's real symbol (the thunk's callee).
    callee: String,
    /// The wrapped method's return type and explicit parameter types (NOT
    /// including a bound method's leading `this`).
    ret: IrType,
    params: Vec<IrType>,
    /// `true` for a bound instance method ref: the thunk forwards `$self` as the
    /// method's leading `this`. `false` for a static ref (drops `$self`).
    bound: bool,
}

/// Composite resolution key for a generic-method monomorph:
/// `(owner, method name, type_codes(args))`. Keying by the triple (rather than
/// the mangled symbol) means resolution never re-parses a symbol and two owners
/// can never alias. In task GM-A1 the `owner` slot is always `None` (so the
/// produced key/symbol is byte-identical to the old name-only mangling); later
/// tasks fill it from the enclosing/receiver type.
type GenMKey = (Option<StructId>, String, String);

/// A generic-method monomorph to lower. `lower_program` re-finds the decl via
/// `(owner, name)` and emits its body with `env` (its type-param bindings).
/// `sym` is the owner-mangled IR symbol used as the function name and call
/// target. In task GM-A1 `owner` is always `None`, so `sym` equals the old
/// name-only `mangle_generic` output.
struct GenMethodMono {
    owner: Option<StructId>,
    /// Owner-mangled IR symbol (the lowered function's name / call target).
    sym: String,
    /// Template method name (used to re-find the decl for emission).
    name: String,
    /// The method's own type-parameter bindings.
    env: Vec<(String, IrType)>,
}

impl StructTable {
    fn build(files: &[SourceFile<'_>]) -> Self {
        let mut t = StructTable::default();
        // 0. Register the well-known `$Func` value-struct FIRST so it gets
        //    `StructId(0)` and `func_struct` genuinely points at it (the
        //    default-id hazard: `func_struct` defaults to `StructId(0)`, so the
        //    default MUST be a real `$Func`). `$Func` = `{ code: Ptr, target:
        //    Ptr }` is the uniform two-word function-value representation used in
        //    closure-carrying positions (param/local/return) by `lower_value_ty`.
        //    Registering it first shifts every subsequent struct's id by one,
        //    which is safe: ids are only ever obtained via registration
        //    (`StructId(t.defs.len())`) or `by_name`/loop indices — nothing
        //    hardcodes a numeric id.
        t.func_struct = register_func_struct(&mut t);
        // MX-T2: own a copy of each file's source, indexed by its position in
        // `files` (NOT by `FileId`, which is sparse — prelude files are
        // `FileId(10_000+i)`). `collect_mixins` records each `MixinDef.src_file`
        // as this same index, so `srcs[def.src_file]` resolves the body's source
        // at splice time (MX-T3). Done once up front; the index is stable for the
        // collection pass below.
        t.srcs = files.iter().map(|f| f.src.to_string()).collect();
        // N15: index every type's full nested name (the scoped resolver).
        crate::scope::build(files.iter().map(|f| (&f.unit.items[..], f.src)));
        // 1. Register every non-generic type's name/id, and int-backed enums.
        for f in files {
            register_struct_names(&f.unit.items, "", f.src, &mut t);
            register_enums(&f.unit.items, f.src, &mut t);
        }
        // N8: which member names have an int-backed enum type (methods'
        // return types, fields, properties) — so a bare `.Case` compared with
        // `x.Kind()` / `mKind` resolves against that enum.
        for f in files {
            register_member_enums(&f.unit.items, f.src, &mut t);
        }
        // 1b. Reclassify payload-bearing enums as tagged-union structs *before*
        //     members/signatures fill — so a `Shape`-typed param/field/return
        //     resolves to the struct everywhere (the call site's recorded sig and
        //     the function definition agree). `fill_type_struct` skips enums
        //     (struct_kind = None), so it won't clobber the synthetic layout.
        for f in files {
            register_payload_enums(&f.unit.items, f.src, &mut t);
        }
        // 1c. N6: a first delegate registration, so a generic method's
        //     `Func<T, R>` param is a `$Func` when its monomorph sig is recorded
        //     during instantiation collection (step 3). Step 3c re-registers once
        //     the monomorphs exist (a delegate naming `List<int32>`).
        for f in files {
            register_delegates(&f.unit.items, f.src, &mut t);
        }
        // 2. Index generic declarations by name (with their owning file's src),
        //    so an instantiation can find the template and its parameter names.
        let mut generics: GenericDecls = HashMap::new();
        for f in files {
            index_generic_decls(&f.unit.items, f.src, &mut generics);
        }
        let mut gmethods: GenMethodDecls = HashMap::new();
        for f in files {
            index_generic_methods(&f.unit.items, f.src, &t, &mut gmethods);
        }
        // N8: the inference shape of every generic method, by name.
        t.gen_shapes = gen_shapes_of(&gmethods);
        // N8: function-typed fields, by name.
        for f in files {
            register_field_fn_sigs(&f.unit.items, f.src, &mut t);
        }
        // 3. Collect generic instantiations across the program; register one
        //    monomorphized type per distinct (generic, concrete-args) pair.
        let mut monos: MonoList = Vec::new();
        let mut seen: Vec<String> = Vec::new();
        for f in files {
            collect_insts_items(
                &f.unit.items,
                f.src,
                &generics,
                &gmethods,
                &mut t,
                &mut seen,
                &mut monos,
                &[],
            );
        }
        // 3b. Register a synthetic value struct per distinct tuple shape used in a
        //     type position. Must precede the field/member fill below: a method's
        //     `(int32,int32)` return/param and a tuple field have to resolve to the
        //     struct when their signatures are built, or they'd default to a
        //     pointer. Element types need only names/kinds (step 1) and monos
        //     (step 3), not filled fields, so here is early enough.
        for f in files {
            register_tuples(&f.unit.items, f.src, &mut t);
        }
        // 3c. N4/DE-T1: named concrete delegate signatures, before any member
        //     signature or `event` field is filled.
        for f in files {
            register_delegates(&f.unit.items, f.src, &mut t);
        }
        // 4. Fill ordinary types, then each monomorph's members with its env,
        //    and record the monomorphs so lowering can emit their method bodies.
        for f in files {
            fill_struct_fields(&f.unit.items, f.src, &mut t);
        }
        for (id, decl, decl_src, env) in &monos {
            let kind = struct_kind(decl).unwrap_or(StructKind::Value);
            fill_members_at(decl, *id, kind, env, decl_src, &mut t, true);
            t.monos
                .push((*id, decl.name.text(decl_src).to_string(), env.clone()));
        }
        // 4c. Generic payload enums: overwrite each enum monomorph's (empty) layout
        //     with its tagged-union fields, resolving payload types through the
        //     mono env (`Opt<int>` → `{$disc, $p0:i32}`). After the fill above, which
        //     leaves an enum mono field-less.
        for (id, decl, decl_src, env) in &monos {
            if decl.kind == TypeKind::Enum {
                register_payload_enum_mono(*id, decl, decl_src, env, &mut t);
            }
        }
        // 4c-bis. GM-B1: now the full type-mono table (`t.monos`) exists, index
        //     each type monomorph's generic methods under `(Some(mono_id), name)`
        //     using the *template's* decl, so an instance generic call on a
        //     generic owner (`List<int32>.Map<R>`) resolves its decl (collection
        //     below) and emission can re-find it. Must follow step 4 (monos
        //     filled) and precede the second collection pass that records them.
        index_gmethods_on_monos(&t.monos, &generics, &mut gmethods);
        // 4d. Second generic-instantiation pass, now that fields are filled
        //     (GM-A3a). A *field-receiver* instance generic call `this.f.M<T>(…)`
        //     needs `f`'s declared type, which `instance_recv_owner` reads from
        //     `t.defs[owner].fields` — empty during step 3. Also records
        //     generic-method monomorphs on generic owners (GM-B1), now that the
        //     `(Some(mono_id), name)` decl entries exist (4c-bis above) and the
        //     owner-mono env is available in `t.monos` for the combined env.
        //     Re-running with the SAME `seen` set means no type monomorph is
        //     re-registered (all were discovered syntactically in step 3, before
        //     fields mattered), and the gen-method dedup
        //     (`gen_method_sigs.contains_key`) appends only the newly-resolvable
        //     field-receiver / generic-owner monomorphs. The throwaway `monos`
        //     stays empty (everything is already `seen`).
        let mut monos2: MonoList = Vec::new();
        for f in files {
            collect_insts_items(
                &f.unit.items,
                f.src,
                &generics,
                &gmethods,
                &mut t,
                &mut seen,
                &mut monos2,
                &[],
            );
        }
        // N6: a generic-method monomorph first resolvable here (a field
        // receiver, a generic owner) now collects the instantiations its own
        // signature and body name (`record_method_inst`), so this pass can
        // register a few late type monomorphs. Fill and record them exactly as
        // step 4 does (they are leaves: nothing registered earlier lays out a
        // field of their type, which would have resolved in pass 1).
        for (id, decl, decl_src, env) in &monos2 {
            let kind = struct_kind(decl).unwrap_or(StructKind::Value);
            fill_members_at(decl, *id, kind, env, decl_src, &mut t, true);
            t.monos.push((*id, decl.name.text(decl_src).to_string(), env.clone()));
            if decl.kind == TypeKind::Enum {
                register_payload_enum_mono(*id, decl, decl_src, env, &mut t);
            }
        }
        monos.extend(monos2);
        // 4e. Itables (IT-T2): populate the interface data tables now that every
        //     type's name/id and member layout exist, and BEFORE inheritance /
        //     vtable composition (so IT-T3's `apply_itables` can read `imethods`
        //     and `iface_bases` after `apply_vtables`). `fill_iface_members`
        //     records each interface's instance/non-generic method slots (base-
        //     interface methods first, transitively flattened) into
        //     `imethods`/`idefaults`; `collect_iface_bases` routes each class's
        //     interface bases into `iface_bases` (transitively flattened, value
        //     structs and interfaces skipped). `explicit_impls` was filled by the
        //     `Member::Method` arm during the member fill above.
        fill_iface_members(files, &monos, &mut t);
        collect_iface_bases(files, &monos, &mut t);
        // 5. Compose single inheritance once every type's own layout is filled,
        //    then lay out vtables (which inherit/override across that hierarchy).
        apply_inheritance(&mut t);
        apply_vtables(&mut t);
        // 5b. Itables (IT-T3): compose each implemented interface's methods into
        //     the class vtables at a globally-fixed per-interface slot base. Runs
        //     immediately after `apply_vtables` so every class's `vimpls` length
        //     is final (including generic-class monomorphs) and `methods[class]`
        //     already includes inherited methods (`apply_inheritance` ran). After
        //     this, a class implementing an interface has the impl symbol sitting
        //     in its (grown, null-padded) vtable at the interface's slot base; the
        //     call site does not dispatch through it yet (that is IT-T5).
        apply_itables(&mut t);
        // MX-T2: collect every declared mixin into `t.mixins` (collection only —
        // expansion is MX-T3). Runs last, after `by_name` is fully populated (so a
        // member mixin's owner id resolves) and `srcs` is filled (so `src_file`
        // indexes correctly). Walks each file at its `files`-slice index so the
        // recorded `src_file` matches `srcs`. Behavior-preserving: nothing reads
        // `t.mixins` during lowering yet.
        for (i, f) in files.iter().enumerate() {
            collect_mixins(&f.unit.items, "", i, f.src, &mut t);
        }
        // Default-id hazard guard: `func_struct` must genuinely be the `$Func`
        // value-struct (registered first, at `StructId(0)`), with exactly two
        // `Ptr` fields. If this ever fails, an unset/aliased `func_struct` would
        // silently point at the wrong (or no) struct.
        let fd = &t.defs[t.func_struct.0 as usize];
        debug_assert_eq!(t.func_struct, StructId(0), "$Func must be StructId(0)");
        debug_assert_eq!(fd.name, "$Func", "func_struct must name the $Func struct");
        debug_assert!(
            fd.fields.len() == 2
                && fd.fields[0].ty == IrType::Ptr
                && fd.fields[1].ty == IrType::Ptr,
            "$Func must have exactly two Ptr fields (code, target)"
        );
        // RF-T3: the per-id `policies` Vec must stay in lockstep with `defs` (one
        // entry per minted struct id), so `policies[id]` is always valid when
        // populating `Module::type_meta`.
        debug_assert_eq!(
            t.policies.len(),
            t.defs.len(),
            "RF-T3: policies must be parallel to defs (lockstep at every id-minting site)"
        );
        // CA-T1: `type_attr_data` is parallel to `defs`/`policies` (one entry per
        // minted id — empty at the synthetic minters, the collected vec at
        // `register_type_struct`). A missed minting site panics here in a debug
        // build (caught by `cargo test`), the lockstep invariant's detector.
        debug_assert_eq!(
            t.type_attr_data.len(),
            t.defs.len(),
            "CA-T1: type_attr_data must be parallel to defs (lockstep at every id-minting site)"
        );
        t
    }

    /// The IR type naming `name`: a value struct → `Struct(id)`, a class →
    /// `Ref(id)`, an interface → `Ref(id)` (pointer-like; the nominal id carries
    /// the interface identity). `None` if `name` isn't a registered type.
    fn ty_of(&self, name: &str) -> Option<IrType> {
        self.by_name
            .get(name)
            .map(|&id| match self.kinds[id.0 as usize] {
                StructKind::Value => IrType::Struct(id),
                // An interface-typed value is a plain pointer to some object
                // body (itables.md §4); it lowers to `Ref(iface_id)` just like
                // a class so coercion/ABI treat it uniformly as `ptr`.
                StructKind::Ref | StructKind::Interface => IrType::Ref(id),
            })
    }

    /// The constructor of `id` taking `arity` explicit args (its `params`
    /// include the leading `this`, so it has `arity + 1` entries).
    /// N9: among the ctors of `id` taking `tys.len()` args, the one whose
    /// parameter types fit `tys` best (ties keep the first declared).
    fn ctor_for_tys(&self, id: StructId, tys: &[IrType]) -> Option<MethodSig> {
        let mut best: Option<(&MethodSig, u32)> = None;
        for c in &self.ctors[id.0 as usize] {
            if c.params.len() != tys.len() + 1 {
                continue;
            }
            let score: u32 = c.params[1..].iter().zip(tys).map(|(f, a)| type_affinity(*f, *a)).sum();
            if best.is_none_or(|(_, b)| score > b) {
                best = Some((c, score));
            }
        }
        best.map(|(c, _)| c.clone())
    }

    fn ctor_for(&self, id: StructId, arity: usize) -> Option<MethodSig> {
        self.ctors[id.0 as usize]
            .iter()
            .find(|c| c.params.len() == arity + 1)
            .cloned()
    }

    /// The ctor analogue of [`pick_overload_partial`] (§3.2), used ONLY under the
    /// `has_pending` fork — the non-pending path keeps the arity-only
    /// [`ctor_for`] fast path verbatim. Selects a ctor of `id` by arity plus the
    /// shape gate on pending slots: among ctors whose explicit-arity matches
    /// `arg_shapes.len()`, a concrete slot scores by [`type_affinity`] against the
    /// formal param (past the leading `this`), a *compatible* pending slot adds
    /// +1, and an *incompatible* pending slot DISQUALIFIES the ctor. Ties keep the
    /// first-registered ctor (`>` is strict). `None` if no ctor survives — the
    /// caller then diagnoses/recovers rather than constructing against a wrong
    /// param type. (Ctors are not variadic, so arity is an exact match.)
    // Used under the `has_pending` fork wired in TA-5 (`lower_new`) and TA-6
    // (`construct_value_struct`).
    fn ctor_for_partial(&self, id: StructId, arg_shapes: &[ArgShape]) -> Option<MethodSig> {
        let mut best: Option<(&MethodSig, u32)> = None;
        'ctor: for c in &self.ctors[id.0 as usize] {
            // Explicit params past the leading `this`; arity must match exactly.
            let Some(formal) = c.params.get(1..) else {
                continue;
            };
            if formal.len() != arg_shapes.len() {
                continue;
            }
            let mut raw: u32 = 0;
            for (f, s) in formal.iter().zip(arg_shapes) {
                raw += match s {
                    ArgShape::Concrete(a) => type_affinity(*f, *a),
                    ArgShape::Pending(kind) => {
                        if pending_shape_compatible(*kind, *f, self) {
                            1
                        } else {
                            continue 'ctor; // incompatible pending slot → disqualify
                        }
                    }
                };
            }
            if best.is_none_or(|(_, bs)| raw > bs) {
                best = Some((c, raw));
            }
        }
        best.map(|(c, _)| c.clone())
    }

    fn dtor_of(&self, id: StructId) -> Option<String> {
        self.dtors[id.0 as usize].clone()
    }
}

/// Index top-level/namespace generic type declarations by name, paired with
/// their owning file's `src` (parameter names + member text are read from it).
fn index_generic_decls<'a>(items: &'a [Item], src: &'a str, out: &mut GenericDecls<'a>) {
    for item in items {
        match item {
            Item::Namespace {
                body: Some(body), ..
            } => index_generic_decls(body, src, out),
            // Generic value structs / classes — and generic *layoutable payload
            // enums* (`Option<T>`, and MX-T4.5 `Result<T,E>` with instance methods
            // like `Unwrap`), which monomorphize into tagged-union structs the same
            // way (their `struct_kind` is `None`, so name them explicitly).
            // `enum_is_layoutable` (not `enum_is_simple`) so a method/property-
            // bearing generic payload enum is collected — its methods then emit at
            // the mono id like any generic type's, the precondition for a generic
            // enum *instance* method that `switch (this)` to monomorphize + run.
            // Generic *interfaces* ARE collected as of GI-T0 (generic-interfaces.md
            // §3.1 / SPRINT-PLAN-4 GI-T0): `struct_kind` returns `Some(Interface)`,
            // so a generic interface enters the `(name, arity)` map and is
            // monomorphized when requested — `IFaceD<int16>` registers `IFaceD$i16`
            // (`record_inst` mints `kinds[mono] = Interface` via `struct_kind`,
            // `lower.rs:1781`) and resolves to `Ref(mono_id)` (`lower_ty_env` /
            // `ty_of`, `lower.rs:13226`/`:654`) instead of the prior `Ptr` fallback.
            // The mono is born with EMPTY-but-present itable vecs; its `imethods`
            // fill (Seam C) is GI-T2 — until then a mono interface in a type
            // position registers but carries no slots (no dispatch), behavior-neutral
            // (GI-PRE standalone-isolation: no existing corpus class panics).
            Item::Type(td)
                if !td.generic_params.is_empty()
                    && (struct_kind(td).is_some()
                        || (td.kind == TypeKind::Enum
                            && enum_has_payload(td)
                            && enum_is_layoutable(td))) =>
            {
                // MX-T5: key by (name, arity) so `Result<T>` and `Result<T, E>`
                // don't shadow each other (FIRST-WINS within an arity is fine —
                // the prelude decl wins over a same-arity corpus fixture, the
                // intended single-canonical-Result reconciliation).
                out.entry((td.name.text(src).to_string(), td.generic_params.len()))
                    .or_insert((td, src));
                index_nested_generic_decls(td, src, out);
            }
            Item::Type(td) => index_nested_generic_decls(td, src, out),
            _ => {}
        }
    }
}

/// N13: generic types nested in a type (`class Outer { class Gen<T> {} }`)
/// are indexed by their simple name, as top-level ones are.
fn index_nested_generic_decls<'a>(td: &'a TypeDecl, src: &'a str, out: &mut GenericDecls<'a>) {
    let _sg = crate::scope::enter_decl(td);
    let _sg = crate::scope::enter_decl(td);
    for m in &td.members {
        if let Member::Nested(n) = m {
            if !n.generic_params.is_empty()
                && (struct_kind(n).is_some()
                    || (n.kind == TypeKind::Enum && enum_has_payload(n) && enum_is_layoutable(n)))
            {
                out.entry((n.name.text(src).to_string(), n.generic_params.len()))
                    .or_insert((n, src));
            }
            index_nested_generic_decls(n, src, out);
        }
    }
}

/// Generic-method decl index: `(owner, name)` -> the overloads declared under
/// that owner+name (each `(member, src)`). The value is a `Vec` so a single
/// owner can carry multiple same-named overloads. GM-A2 keys each decl under
/// BOTH `(Some(owner), name)` (the enclosing type's id) AND `(None, name)` —
/// the latter is the *retained* bare-cross-class fallback bucket so a bare
/// cross-class static call (e.g. `list_hof.bf`'s `Map`/`Filter`/`Fold`, called
/// bare from another class) keeps resolving exactly as before.
type GenMethodDecls<'a> = HashMap<(Option<StructId>, String), Vec<(&'a Member, &'a str)>>;

/// N8: how to infer a generic method's type arguments from a call's value
/// arguments: its value arity, and for each type parameter the index of the
/// first value parameter declared as exactly that parameter (`T a`, `ref T
/// a`). A type parameter no value parameter names (`R Make<R>()`) is `None`
/// — not inferable; the call must spell its type arguments.
#[derive(Clone, Debug, Default)]
struct GenShape {
    arity: usize,
    from: Vec<Option<usize>>,
}

fn gen_shapes_of(gmethods: &GenMethodDecls) -> HashMap<String, Vec<GenShape>> {
    let mut out: HashMap<String, Vec<GenShape>> = HashMap::new();
    for ((owner, name), decls) in gmethods {
        if owner.is_some() {
            continue; // every decl is also in its `(None, name)` bucket
        }
        for (m, src) in decls {
            let Member::Method { generic_params, params, .. } = m else {
                continue;
            };
            let from = generic_params
                .iter()
                .map(|gp| {
                    let g = gp.name.text(src);
                    params.iter().position(|p| match &p.ty {
                        AstType::Path { segments, .. } => {
                            segments.len() == 1
                                && segments[0].args.is_empty()
                                && segments[0].name.text(src) == g
                        }
                        _ => false,
                    })
                })
                .collect();
            out.entry(name.clone()).or_default().push(GenShape {
                arity: params.len(),
                from,
            });
        }
    }
    out
}

/// N8: the static type of a call argument for type-argument inference. A
/// deliberately shallow typing that the monomorph collector and the call
/// site both run (they must agree, or the inferred monomorph would not
/// exist): literals, a local/param by its declared type (`lookup`), `ref` /
/// `out` / `mut x`, a cast, parentheses. `None` for anything else.
fn infer_arg_ty(
    e: &Expr,
    src: &str,
    t: &StructTable,
    env: &[(String, IrType)],
    lookup: &dyn Fn(&str) -> Option<IrType>,
) -> Option<IrType> {
    match e {
        Expr::Paren { inner, .. } => infer_arg_ty(inner, src, t, env, lookup),
        Expr::Int(_) => Some(IrType::I64),
        Expr::Float(s) => {
            let txt = s.text(src);
            Some(if txt.ends_with('f') || txt.ends_with('F') { IrType::F32 } else { IrType::F64 })
        }
        Expr::Bool(_) => Some(IrType::Bool),
        Expr::Char(_) => Some(IrType::U8),
        Expr::Ident(s) => lookup(s.text(src)),
        // N14: `this` of a class is `Ref(class)` (both lookups answer it).
        Expr::This(_) => lookup("this"),
        Expr::Prefix {
            kw: PrefixKw::Ref | PrefixKw::Out | PrefixKw::Mut,
            operand,
            ..
        } => infer_arg_ty(operand, src, t, env, lookup),
        Expr::Cast { ty, .. } => Some(lower_ty_env(ty, src, t, env)),
        _ => None,
    }
}

/// N8: infer `name`'s type arguments from `args` — the first declaration of
/// that name whose value arity matches and whose every type parameter is
/// named by some value parameter with an inferable argument.
fn infer_targs(
    name: &str,
    args: &[Expr],
    src: &str,
    t: &StructTable,
    env: &[(String, IrType)],
    lookup: &dyn Fn(&str) -> Option<IrType>,
) -> Option<Vec<IrType>> {
    t.gen_shapes.get(name)?.iter().filter(|g| g.arity == args.len()).find_map(|g| {
        g.from
            .iter()
            .map(|ix| infer_arg_ty(&args[(*ix)?], src, t, env, lookup))
            .collect::<Option<Vec<IrType>>>()
    })
}

/// Index generic methods (those with type parameters) keyed by `(owner, name)`,
/// paired with the owning file's `src`. Each decl is inserted under both its
/// enclosing type's id (`Some(owner)`) — resolved via `by_name`, populated in
/// the pre-pass step 1 before this runs — and under `(None, name)`, the retained
/// bare-cross-class fallback bucket.
fn index_generic_methods<'a>(
    items: &'a [Item],
    src: &'a str,
    t: &StructTable,
    out: &mut GenMethodDecls<'a>,
) {
    for item in items {
        match item {
            Item::Namespace {
                body: Some(body), ..
            } => index_generic_methods(body, src, t, out),
            Item::Type(td) => {
                // The enclosing type's registered id (None for an unregistered
                // type — e.g. a generic *template* or interface, which has no
                // concrete owner here; its decls still land in the None bucket).
                let owner = t.by_name.raw(&crate::scope::reg_name(td, src)).copied();
                let _sg = crate::scope::enter_decl(td);
                for m in &td.members {
                    if let Member::Method {
                        name,
                        generic_params,
                        ..
                    } = m
                        && !generic_params.is_empty()
                    {
                        let nm = name.text(src).to_string();
                        // Owner-keyed entry: same-class and qualified calls find
                        // the decl under the precise owner, fixing §107 collisions.
                        if let Some(owner) = owner {
                            out.entry((Some(owner), nm.clone()))
                                .or_default()
                                .push((m, src));
                        }
                        // Retained None bucket: bare cross-class static calls.
                        out.entry((None, nm)).or_default().push((m, src));
                    }
                }
            }
            _ => {}
        }
    }
}

/// GM-B1: index a generic *type* monomorph's generic methods under
/// `(Some(mono_id), name)`, pointing at the **template's** decl.
///
/// A generic method on a generic owner (`List<int64>.Map<R>`) has its decl on
/// the generic *template* `List<T>`, which is never registered (only its monos
/// are) — so `index_generic_methods` files that decl only in the `(None, name)`
/// bucket. To resolve an *instance* call `lst.Map<R>(…)` on a `List<int32>`
/// receiver, both collection (`record_method_inst`) and emission (the gen-method
/// loop) look the decl up under `(Some(owner_mono_id), name)`. This helper makes
/// that key resolve by re-using the *template's* `(member, src)` for every type
/// monomorph in `t.monos`, keyed at the monomorph's id.
///
/// **Ordering (doc §9 B1):** must run only *after* the full type-mono table
/// (`t.monos`) exists — a `List<int32>` mono may be registered late in source
/// order, so owner-mono prefixes can't be resolved during the first collection.
/// Run once after step 4 (build) and once before the gen-method emission loop
/// (lower_program). Idempotent re-runs only re-append identical `(member, src)`
/// pairs; overload arity selection at the use site stays correct.
fn index_gmethods_on_monos<'a>(
    monos: &[MonoRecord],
    generics: &GenericDecls<'a>,
    out: &mut GenMethodDecls<'a>,
) {
    for (mono_id, gen_name, env) in monos {
        // MX-T5: the mono's env length is its type-arg arity — match the decl of
        // that exact arity (so a `Result<int32>` mono finds `Result<T>`, not
        // `Result<T, E>`).
        let Some(&(td, td_src)) = generics.get(&(gen_name.clone(), env.len())) else {
            continue;
        };
        let _sg = crate::scope::enter_decl(td);
        for m in &td.members {
            if let Member::Method {
                name,
                generic_params,
                ..
            } = m
                && !generic_params.is_empty()
            {
                out.entry((Some(*mono_id), name.text(td_src).to_string()))
                    .or_default()
                    .push((m, td_src));
            }
        }
    }
}

/// Register the well-known `$Func` value-struct `{ code: Ptr, target: Ptr }`
/// and return its id. Called FIRST in [`StructTable::build`] so it is
/// `StructId(0)` (see the `func_struct` field's default-id note). Both fields
/// are opaque `Ptr`, so there is one `$Func` layout independent of the function
/// signature (no monomorph explosion). Pushes onto every parallel per-id vector
/// (as the other registration helpers do) to keep the table well-formed.
fn register_func_struct(t: &mut StructTable) -> StructId {
    let id = StructId(t.defs.len() as u32);
    let fields = vec![
        FieldDef {
            name: "code".into(),
            ty: IrType::Ptr,
        },
        FieldDef {
            name: "target".into(),
            ty: IrType::Ptr,
        },
    ];
    let nfields = fields.len();
    t.defs.push(StructDef {
        name: "$Func".into(),
        fields,
    });
    t.kinds.push(StructKind::Value);
    t.prefixes.push("$Func.".into());
    t.ctors.push(Vec::new());
    t.dtors.push(None);
    t.methods.push(HashMap::new());
    t.field_elems.push(vec![None; nfields]);
    t.bases.push(None);
    t.virtuals.push(Vec::new());
    t.vslots.push(HashMap::new());
    t.vimpls.push(Vec::new());
    // itables (IT-T1): keep the per-id Vec fields in lockstep.
    t.iface_bases.push(Vec::new());
    t.imethods.push(Vec::new());
    t.idefaults.push(Vec::new());
    // RF-T3: a synthetic value struct carries no user attributes ⇒ the always-on
    // minimum policy (name+id+size, no field/method tables).
    t.policies.push(ReflectPolicy::TYPE);
    // CA-T1: lockstep with `policies` — a synthetic struct carries no user
    // attributes, so push an EMPTY raw-attr list to keep `type_attr_data`
    // parallel to `defs`.
    t.type_attr_data.push(Vec::new());
    t.by_name.insert("$Func".into(), id);
    id
}

/// Register a monomorphized instantiation as a fresh concrete type and return
/// its id (fields are filled later via [`fill_fields_at`] with the env).
fn register_mono(t: &mut StructTable, mangled: &str, kind: StructKind) -> StructId {
    let id = StructId(t.defs.len() as u32);
    t.defs.push(StructDef {
        name: mangled.to_string(),
        fields: Vec::new(),
    });
    t.kinds.push(kind);
    t.prefixes.push(format!("{mangled}."));
    t.ctors.push(Vec::new());
    t.dtors.push(None);
    t.methods.push(HashMap::new());
    t.field_elems.push(Vec::new());
    t.bases.push(None);
    t.virtuals.push(Vec::new());
    t.vslots.push(HashMap::new());
    t.vimpls.push(Vec::new());
    // itables (IT-T1): keep the per-id Vec fields in lockstep.
    t.iface_bases.push(Vec::new());
    t.imethods.push(Vec::new());
    t.idefaults.push(Vec::new());
    // RF-T3: a monomorph / tuple / synthetic struct carries no user attributes
    // here (a generic *template*'s attributes are NOT yet propagated to its
    // monomorphs — a v1 simplification), so it gets the always-on minimum policy.
    t.policies.push(ReflectPolicy::TYPE);
    // CA-T1: lockstep with `policies` — a monomorph carries no propagated
    // attributes yet (custom-attributes.md §5 deferred), so push an EMPTY list.
    t.type_attr_data.push(Vec::new());
    t.by_name.insert(mangled.to_string(), id);
    id
}

/// Pre-pass: register a synthetic value struct for each distinct tuple shape
/// that appears in a type position, so every `(int32, int32)` resolves to one
/// `Struct(id)` whose fields are named "0", "1", … . Generic *templates* are
/// skipped (their tuples carry unresolved `T`s; monomorphs would need their own
/// registration — a follow-on).
fn register_tuples(items: &[Item], src: &str, t: &mut StructTable) {
    for item in items {
        match item {
            Item::Namespace {
                body: Some(body), ..
            } => register_tuples(body, src, t),
            Item::Type(td) if td.generic_params.is_empty() => register_tuples_in_type(td, src, t),
            _ => {}
        }
    }
}

fn register_tuples_in_type(td: &TypeDecl, src: &str, t: &mut StructTable) {
    let _sg = crate::scope::enter_decl(td);
    let _sg = crate::scope::enter_decl(td);
    for m in &td.members {
        match m {
            Member::Field { ty, .. } => register_tuple_type(ty, src, t),
            Member::Method {
                params,
                return_ty,
                body,
                generic_params,
                ..
            } if generic_params.is_empty() => {
                register_tuple_type(return_ty, src, t);
                for p in params {
                    register_tuple_type(&p.ty, src, t);
                }
                if let MethodBody::Block(s) = body {
                    register_tuples_in_stmt(s, src, t);
                }
            }
            Member::Constructor { params, body, .. } => {
                for p in params {
                    register_tuple_type(&p.ty, src, t);
                }
                if let MethodBody::Block(s) = body {
                    register_tuples_in_stmt(s, src, t);
                }
            }
            Member::Property {
                ty, index_params, ..
            } => {
                register_tuple_type(ty, src, t);
                for p in index_params {
                    register_tuple_type(&p.ty, src, t);
                }
            }
            Member::Nested(n) if n.generic_params.is_empty() => register_tuples_in_type(n, src, t),
            _ => {}
        }
    }
}

/// Walk a statement body for tuple types in local declarations (`(int,int) t;`).
fn register_tuples_in_stmt(stmt: &Stmt, src: &str, t: &mut StructTable) {
    match stmt {
        Stmt::Block { stmts, .. } => {
            for s in stmts {
                register_tuples_in_stmt(s, src, t);
            }
        }
        Stmt::Local { ty: Some(ty), .. } => register_tuple_type(ty, src, t),
        Stmt::Locals { decls, .. } => {
            for d in decls {
                register_tuples_in_stmt(d, src, t);
            }
        }
        Stmt::If { then, els, .. } => {
            register_tuples_in_stmt(then, src, t);
            if let Some(e) = els {
                register_tuples_in_stmt(e, src, t);
            }
        }
        Stmt::While { body, .. } | Stmt::DoWhile { body, .. } => {
            register_tuples_in_stmt(body, src, t)
        }
        Stmt::ForEach { body, .. } => register_tuples_in_stmt(body, src, t),
        Stmt::For {
            init,
            init_extra,
            body,
            ..
        } => {
            if let Some(i) = init {
                register_tuples_in_stmt(i, src, t);
            }
            for s in init_extra {
                register_tuples_in_stmt(s, src, t);
            }
            register_tuples_in_stmt(body, src, t);
        }
        Stmt::Defer { body, .. } => register_tuples_in_stmt(body, src, t),
        // IT-T2 (R8): `yield return e;`/`yield break;` declare no typed local and
        // carry only an `Expr` (no `Type`), so — exactly like `Stmt::Return`,
        // which this walker also leaves to the wildcard — there is no tuple TYPE
        // to register. No-op. (After T3 these never reach this walk anyway, the
        // generator body having been rewritten to `__yield.Add(e)` / `return`.)
        Stmt::YieldReturn { .. } | Stmt::YieldBreak { .. } => {}
        _ => {}
    }
}

/// Register the tuple shapes inside `ty` (inner tuples first, so an outer
/// tuple's element type resolves to a concrete `Struct(id)`). A non-tuple
/// composite (`(int,int)*`, `(int,int)[]`) is followed to its element.
/// N11: `int[3][2]` is three `int[2]`s: the first written length is the
/// outer one, but the parser nests the last one outermost. Returns the
/// element type and the lengths in source order.
fn sized_shape<'a>(ty: &'a AstType, src: &str) -> Option<(&'a AstType, Vec<u64>)> {
    let mut dims = Vec::new();
    let mut cur = ty;
    while let AstType::Sized { inner, size, .. } = cur {
        dims.push(sized_len(size, src)?);
        cur = inner;
    }
    dims.reverse();
    Some((cur, dims))
}

/// N11: the length of a fixed-size array `T[N]`: an integer literal.
fn sized_len(size: &Expr, src: &str) -> Option<u64> {
    let Expr::Int(sp) = size else { return None };
    let txt: String = sp.text(src).chars().filter(|c| *c != '_').collect();
    let txt = txt.trim_end_matches(|c: char| matches!(c, 'u' | 'U' | 'l' | 'L'));
    let n = if let Some(h) = txt.strip_prefix("0x").or_else(|| txt.strip_prefix("0X")) {
        u64::from_str_radix(h, 16).ok()?
    } else {
        txt.parse().ok()?
    };
    (n > 0 && n <= 1 << 20).then_some(n)
}

fn register_tuple_type(ty: &AstType, src: &str, t: &mut StructTable) {
    match ty {
        AstType::Tuple { elems, .. } => {
            for e in elems {
                register_tuple_type(e, src, t);
            }
            let etys: Vec<IrType> = elems.iter().map(|e| lower_ty_env(e, src, t, &[])).collect();
            let key = type_codes(&etys);
            if t.tuples.contains_key(&key) {
                return;
            }
            let id = register_mono(t, &format!("$tuple${key}"), StructKind::Value);
            for (i, ety) in etys.iter().enumerate() {
                t.defs[id.0 as usize].fields.push(FieldDef {
                    name: i.to_string(),
                    ty: *ety,
                });
                t.field_elems[id.0 as usize].push(None);
            }
            t.tuples.insert(key, id);
        }
        AstType::Sized { .. } => {
            let Some((base, dims)) = sized_shape(ty, src) else { return };
            register_tuple_type(base, src, t);
            let mut ety = lower_ty_env(base, src, t, &[]);
            if matches!(ety, IrType::Void) {
                return;
            }
            for &n in dims.iter().rev() {
                let key = (type_codes(&[ety]), n);
                let id = match t.sized.get(&key) {
                    Some(&id) => id,
                    None => {
                        let id = register_mono(t, &format!("$sized${}${n}", key.0), StructKind::Value);
                        for i in 0..n {
                            t.defs[id.0 as usize].fields.push(FieldDef { name: i.to_string(), ty: ety });
                            t.field_elems[id.0 as usize].push(None);
                        }
                        t.sized.insert(key, id);
                        t.sized_info.insert(id, (ety, n));
                        id
                    }
                };
                ety = IrType::Struct(id);
            }
        }
        AstType::Pointer { inner, .. }
        | AstType::Nullable { inner, .. }
        | AstType::Array { inner, .. } => register_tuple_type(inner, src, t),
        // MX-T5: recurse into a path's generic args so a tuple nested in a generic
        // arg (`Result<(StringView, int64)>`, `List<(int, int)>`) is registered,
        // not just a tuple in a bare/composite position.
        AstType::Path { segments, .. } => {
            for seg in segments {
                for a in &seg.args {
                    register_tuple_type(a, src, t);
                }
            }
        }
        _ => {}
    }
}

/// Compose single inheritance across the table: each class with a base gains
/// the base's fields (right after its own `$header`), the matching field-element
/// types, and any base methods/destructor it doesn't itself declare. Recursive +
/// memoized, so a chain (`Cat : Dog : Animal`) composes base-first.
fn apply_inheritance(t: &mut StructTable) {
    let mut composed = vec![false; t.defs.len()];
    for i in 0..t.defs.len() {
        compose_inheritance(StructId(i as u32), t, &mut composed);
    }
}

fn compose_inheritance(id: StructId, t: &mut StructTable, composed: &mut [bool]) {
    let i = id.0 as usize;
    if composed[i] {
        return;
    }
    composed[i] = true;
    let Some(base) = t.bases[i] else {
        return;
    };
    compose_inheritance(base, t, composed);
    let b = base.0 as usize;
    // Layout: own `$header`, then the base's (already-composed) non-header
    // fields, then this type's own fields — so a derived pointer is
    // prefix-compatible with the base (a base method reads inherited fields at
    // the same offsets).
    let base_fields: Vec<FieldDef> = t.defs[b].fields.iter().skip(1).cloned().collect();
    let base_elems: Vec<Option<IrType>> = t.field_elems[b].iter().skip(1).cloned().collect();
    let own_fields = t.defs[i].fields.split_off(1);
    t.defs[i].fields.extend(base_fields);
    t.defs[i].fields.extend(own_fields);
    let own_elems = t.field_elems[i].split_off(1);
    t.field_elems[i].extend(base_elems);
    t.field_elems[i].extend(own_elems);
    // Inherit methods (name-level) the derived doesn't override; an inherited
    // sig keeps the base's symbol + `this` type, called on a prefix-compatible
    // derived pointer.
    for (name, sigs) in t.methods[b].clone() {
        t.methods[i].entry(name).or_insert(sigs);
    }
    if t.dtors[i].is_none() {
        let inherited = t.dtors[b].clone();
        t.dtors[i] = inherited;
    }
}

/// The ClassVData global's symbol for a class prefix (`"Animal."` →
/// `"Animal.$cvdata"`). RF-T2: the single canonical per-class header object —
/// a `%ClassVData = { i32 mType, [N x ptr] vtbl }` global — replacing the bare
/// `vtable_name` array. Every `StructKind::Ref` id gets one (entries empty when
/// the class has no virtual/interface methods), and `new` always stores
/// `&classvdata_name(id)` into `$header` (never `Null`). The same prefix
/// convention as `vtable_name`, so monomorphs get distinct globals.
fn classvdata_name(prefix: &str) -> String {
    format!("{prefix}$cvdata")
}

/// RF-T4: the per-type `%struct.Type` constant global's symbol for a type prefix
/// (`"Dog."` → `"Dog.$type"`). This is the metatype `typeof(T)` points at — a
/// SEPARATE constant from the ClassVData header. The same prefix convention as
/// `classvdata_name`, so monomorphs (`Box$int.` → `Box$int.$type`) get distinct
/// Type globals automatically (reflection.md §4.6). Sema emits a `GlobalAddr`
/// of this name from `Expr::TypeOf`; the backend (`emit_metadata`) DEFINES it —
/// the sema↔llvm contract is exactly this symbol name (newbf-sema ⊥ newbf-llvm,
/// like ClassVData).
fn type_global_name(prefix: &str) -> String {
    format!("{prefix}$type")
}

/// RF-T4: the registry's out-of-range sentinel `%struct.Type` global — a never-
/// null "unknown" Type. `typeof` of a non-class / unresolved operand lowers to a
/// `GlobalAddr` of this name (so `.GetName()`/`.GetTypeId()` can't deref null);
/// the backend defines it in `emit_metadata`. Always emitted (even by programs
/// with no reflectable types) so the symbol always resolves.
const TYPE_UNKNOWN_GLOBAL: &str = "__newbf_type_unknown";

/// Compose vtables across the table (recursive, memoized, base-first): inherit
/// the base's slots, let an `override` replace a slot's implementation, and
/// append a new slot for each newly-introduced `virtual` method. Slot indices
/// stay stable from base to derived, so a call site resolves the slot from the
/// static type and the receiver's vtable supplies the runtime implementation.
fn apply_vtables(t: &mut StructTable) {
    let mut done = vec![false; t.vimpls.len()];
    for i in 0..t.vimpls.len() {
        compose_vtable(StructId(i as u32), t, &mut done);
    }
}

fn compose_vtable(id: StructId, t: &mut StructTable, done: &mut [bool]) {
    let i = id.0 as usize;
    if done[i] {
        return;
    }
    done[i] = true;
    if let Some(base) = t.bases[i] {
        compose_vtable(base, t, done);
        let b = base.0 as usize;
        t.vslots[i] = t.vslots[b].clone();
        t.vimpls[i] = t.vimpls[b].clone();
    }
    for (name, full) in t.virtuals[i].clone() {
        if let Some(&slot) = t.vslots[i].get(&name) {
            t.vimpls[i][slot] = full;
        } else {
            let slot = t.vimpls[i].len();
            t.vslots[i].insert(name, slot);
            t.vimpls[i].push(full);
        }
    }
}

/// Whether two IR types are ABI-compatible for an itable slot (itables.md §5 T3):
/// equal types match, and any two pointer-likes match (all pointers/refs lower to
/// the same LLVM `ptr`, so a concrete impl may legitimately name a different
/// nominal id than the interface slot signature — e.g. `Ref(square)` vs
/// `Ref(ishape)` for `this`, or a `Ref(class)` arg vs an `Ref(iface)` formal).
/// A non-pointer scalar (int/float width, struct id) must match exactly, or
/// `call_indirect` through the slot would read/write the wrong ABI.
fn abi_compatible(a: IrType, b: IrType) -> bool {
    a == b || (a.is_pointer() && b.is_pointer())
}

/// IT-T3 — Compose itables into the class vtables (itables.md §4/§5/§9 T3).
///
/// For every CLASS, each implemented interface's methods are appended to the
/// class vtable at a **globally-fixed per-interface slot base**, so the concrete
/// class is not needed at a dispatch site (IT-T5): the slot for `(I, method k)`
/// is `iface_slot_base[I] + k` in every implementer.
///
/// Slot-base assignment (itables.md §4, exact): `N = max over ALL ids of
/// vimpls[c].len()` (the longest class vtable across the whole table, monomorphs
/// included). Walk interfaces in `StructId` order with cursor `base = N`; each
/// interface `I` gets `iface_slot_base[I] = base`, then `base += imethods[I]`.
/// Because every class's class block is `[0, vimpls[c].len()) ⊆ [0, N)`, no
/// interface block ever overlaps a class block or another interface block — so
/// growing each implementer's `vimpls` to cover its used iface slots (null-padding
/// any gap) is bounds-safe.
///
/// Per-class impl resolution for slot `(name, isig)` at index `k` of interface
/// `iface`: (1) `explicit_impls[(class, iface, name)]`; else (2) `pick_overload`
/// over `methods[class]` (which includes INHERITED methods — `apply_inheritance`
/// ran first); else (3) the interface default `idefaults[iface][k]`; else (4) an
/// empty-string placeholder (→ `const_null` slot via `emit_classvdata`). Before
/// wiring a chosen impl its non-pointer param/return types are asserted equal to
/// the slot signature's (`abi_compatible`); a mismatch falls back to the null
/// placeholder rather than an ill-typed `call_indirect` target.
///
/// Value structs and interfaces themselves get no itable slots (a value struct
/// listing an interface base is boxing, out of scope — and has no vtable to
/// dispatch through). This composes only the slot tables; it changes no call site
/// (IT-T5) and emits no default-method body (IT-T6).
fn apply_itables(t: &mut StructTable) {
    let nids = t.vimpls.len();
    // (2) N = the longest class vtable across the WHOLE table (monomorphs
    // included), so every interface block sits strictly after every class block.
    let n = t.vimpls.iter().map(|v| v.len()).max().unwrap_or(0);
    // (2) Global per-interface slot base: walk interfaces in StructId order from
    // cursor `N`, reserving `imethods[I].len()` slots for each.
    let mut base = n;
    for i in 0..nids {
        let id = StructId(i as u32);
        if is_interface(t, id) {
            t.iface_slot_base.insert(id, base);
            base += t.imethods[i].len();
        }
    }
    // (3) Per-class composition. Iterate classes only; value structs/interfaces
    // are skipped (their `iface_bases` is empty by construction in IT-T2, but the
    // kind guard makes the intent explicit and tolerates a stray entry).
    for i in 0..nids {
        let class = StructId(i as u32);
        if !matches!(t.kinds[i], StructKind::Ref) {
            continue;
        }
        // Clone the per-class iface list so the loop body can borrow `t` mutably.
        let ifaces = t.iface_bases[i].clone();
        // The class block's length BEFORE any interface block is composed: an
        // earlier-composed block may sit at a HIGHER base than a later one (the
        // `iface_bases` order is base-first, slot bases are StructId order — a
        // mono `IB$i16` is minted before the `IA$i16` its template drags in), so
        // the keystone compares against the class block, not the grown vec.
        let class_len = t.vimpls[i].len();
        for iface in ifaces {
            let slot_base = t.iface_slot_base[&iface];
            // Bounds keystone (itables.md §4): the interface block starts at or
            // beyond this class's class block, so no interface slot overwrites a
            // class virtual slot. Distinct interfaces never share slots (disjoint
            // global ranges).
            debug_assert!(
                slot_base >= class_len,
                "iface block (base {slot_base}) overlaps class block (len {class_len}) for class {i}"
            );
            let slots = t.imethods[iface.0 as usize].clone();
            for (k, (name, isig)) in slots.iter().enumerate() {
                let target_slot = slot_base + k;
                // Resolve the impl symbol in priority order.
                let sym = resolve_itable_impl(t, class, iface, name, isig, k);
                // Grow `vimpls[class]` so `target_slot` is in range, null-padding
                // the gap (between the class block and the first iface block, and
                // between non-contiguous iface blocks) with empty strings —
                // `emit_classvdata` lowers an empty entry to `const_null`.
                if t.vimpls[i].len() <= target_slot {
                    t.vimpls[i].resize(target_slot + 1, String::new());
                }
                t.vimpls[i][target_slot] = sym;
            }
        }
    }
}

/// Resolve the implementing symbol for interface slot `(name, isig)` (index `k`
/// of `iface`) on `class`, per itables.md §5 T3: explicit impl → same-name
/// overload (incl. inherited) → interface default → null placeholder. Returns the
/// impl symbol, or an empty string (→ null slot) when unresolved or ABI-mismatched.
fn resolve_itable_impl(
    t: &StructTable,
    class: StructId,
    iface: StructId,
    name: &str,
    isig: &MethodSig,
    k: usize,
) -> String {
    // The interface slot's formal params past the leading `this`.
    let formals: &[IrType] = if isig.params.is_empty() {
        &[]
    } else {
        &isig.params[1..]
    };
    // (1) Explicit interface implementation `Ret IFace.Member(…)`.
    if let Some(sig) = t
        .explicit_impls
        .get(&(class, iface, name.to_string()))
        .filter(|sig| itable_abi_matches(sig, isig))
    {
        return sig.full_name.clone();
    }
    // (2) Implicit same-name method on the class (incl. INHERITED methods —
    // `apply_inheritance` already merged the base's methods into `methods[class]`).
    if let Some(sig) = t.methods[class.0 as usize]
        .get(name)
        .and_then(|cands| pick_overload(cands, formals, /*members=*/ true))
        .filter(|sig| itable_abi_matches(sig, isig))
    {
        return sig.full_name.clone();
    }
    // (3) The interface's own default-body symbol, if this is a default method.
    if let Some(Some(default_sym)) = t.idefaults[iface.0 as usize].get(k) {
        return default_sym.clone();
    }
    // (4) Unresolved required slot → null placeholder. v1 policy (itables.md §4,
    // §10): a null slot segfaults cleanly if ever called, paired with a
    // composition-time diagnostic. `StructTable::build` has no diagnostic sink
    // (diagnostics live in the separate model-graph `resolve_and_check` pass), so
    // this surfaces as a `debug_assert!` — loud in test/debug builds, a graceful
    // null slot in release. Routing a real `Diagnostic` would require threading a
    // sink through `build` and every call site (out of IT-T3 scope).
    debug_assert!(
        false,
        "class {} (id {}) does not implement {}.{name}",
        t.prefixes[class.0 as usize],
        class.0,
        t.prefixes[iface.0 as usize],
    );
    String::new()
}

/// ABI assertion (itables.md §5 T3): a chosen impl's non-pointer param/return IR
/// types must equal the interface slot signature's; pointer-likes are
/// ABI-identical and may differ in nominal id (the leading `this` always does:
/// `Ref(class)` impl vs `Ref(iface)` slot). Arity must match too. A mismatch
/// (a sema/typing inconsistency) is logged loud in debug and rejected so the slot
/// falls back to the null placeholder instead of a wrong-typed `call_indirect`.
fn itable_abi_matches(sig: &MethodSig, isig: &MethodSig) -> bool {
    let ok = sig.params.len() == isig.params.len()
        && abi_compatible(sig.ret, isig.ret)
        && sig
            .params
            .iter()
            .zip(&isig.params)
            .all(|(&a, &b)| abi_compatible(a, b));
    debug_assert!(
        ok,
        "itable ABI mismatch: impl {} {:?}->{:?} vs slot {:?}->{:?}",
        sig.full_name, sig.params, sig.ret, isig.params, isig.ret
    );
    ok
}

// --- itables: interface members & bases (itables.md §5 T2) ---------------------

/// An interface's OWN (non-flattened) method slots, keyed by interface id: each
/// entry is `(method name, this-leading slot sig, default-body symbol)` where
/// the default symbol is `Some` for a bodied (default) method, `None` for an
/// abstract one. Built by `collect_iface_own`, consumed by
/// `compose_iface_members`.
type IfaceOwn = HashMap<StructId, Vec<(String, MethodSig, Option<String>)>>;

/// The transitively-flattened (base-first) interface slots per id: the
/// `(name, sig)` slot list paired with the parallel `idefaults` list. Produced
/// by `compose_iface_members`.
type IfaceComposed = HashMap<StructId, (Vec<(String, MethodSig)>, Vec<Option<String>>)>;

/// Per interface id: its direct interface-kind base ids (`interface IB : IA`).
type IfaceLinks = HashMap<StructId, Vec<StructId>>;

/// Whether `id` names an `interface`-kind registered type.
fn is_interface(t: &StructTable, id: StructId) -> bool {
    matches!(t.kinds[id.0 as usize], StructKind::Interface)
}

/// Populate `imethods`/`idefaults` for every interface: each interface's
/// **instance, NON-GENERIC** methods become its slot signature, in declaration
/// order, with **base-interface methods first** (transitive flattening). An
/// abstract (body-less) interface method is recorded directly — it does NOT go
/// through the class-method registration gate (which drops body-less members),
/// so a slot exists for dispatch even though no `full_name` is ever emitted. A
/// default (bodied) method is recorded too, with its default-body symbol in
/// `idefaults[id][k] = Some({IFace.prefix}{Method})`; an abstract one →
/// `None`. `static` and generic interface methods are filtered out so they
/// never consume a slot index (every implementer's layout must agree).
///
/// Defaults are deliberately NOT added to `methods[iface]` (itables.md §5 T2):
/// a class calling a default it overrides would otherwise resolve to a wrong
/// direct call. Defaults reach a class only through the itable slot (IT-T3/T6).
fn fill_iface_members(files: &[SourceFile<'_>], monos: &MonoList<'_>, t: &mut StructTable) {
    // Collect each interface's own (non-flattened) method slots + its base
    // interface ids first, reading the AST. Keyed by interface id.
    let mut own: IfaceOwn = HashMap::new();
    let mut bases: IfaceLinks = HashMap::new();
    for f in files {
        collect_iface_own(&f.unit.items, f.src, t, &mut own, &mut bases);
    }
    // GI-T2 (Seam C): each generic-interface monomorph has no AST decl of its
    // own; fill its slots from the TEMPLATE decl at the minted mono id, with the
    // mono env, into the same maps so the flatten below composes it (and its
    // mono bases, `IB$i16 : IA$i16`) exactly like a non-generic interface.
    for (id, decl, decl_src, env) in monos {
        if decl.kind == TypeKind::Interface {
            let (bvec, slots) = iface_own_slots(decl, *id, decl_src, t, env);
            bases.insert(*id, bvec);
            own.insert(*id, slots);
        }
    }
    // Flatten transitively (base-interface methods first), memoized by id.
    let ids: Vec<StructId> = own.keys().copied().collect();
    let mut composed: IfaceComposed = HashMap::new();
    for id in &ids {
        compose_iface_members(*id, &own, &bases, &mut composed);
    }
    for (id, (methods, defaults)) in composed {
        t.imethods[id.0 as usize] = methods;
        t.idefaults[id.0 as usize] = defaults;
    }
}

/// Walk all type decls (namespaces + nested), recording each interface's OWN
/// instance/non-generic method slots and its base-interface ids.
fn collect_iface_own(
    items: &[Item],
    src: &str,
    t: &StructTable,
    own: &mut IfaceOwn,
    bases: &mut IfaceLinks,
) {
    for item in items {
        match item {
            Item::Namespace {
                body: Some(body), ..
            } => collect_iface_own(body, src, t, own, bases),
            Item::Type(td) => collect_iface_own_type(td, src, t, own, bases),
            _ => {}
        }
    }
}

fn collect_iface_own_type(
    td: &TypeDecl,
    src: &str,
    t: &StructTable,
    own: &mut IfaceOwn,
    bases: &mut IfaceLinks,
) {
    let _sg = crate::scope::enter_decl(td);
    if td.kind == TypeKind::Interface
        && td.generic_params.is_empty()
        && let Some(&id) = t.by_name.raw(&crate::scope::reg_name(td, src))
    {
        let (bvec, slots) = iface_own_slots(td, id, src, t, &[]);
        bases.insert(id, bvec);
        own.insert(id, slots);
    }
    let _sg = crate::scope::enter_decl(td);
    for m in &td.members {
        if let Member::Nested(n) = m {
            collect_iface_own_type(n, src, t, own, bases);
        }
    }
}

/// An interface's direct interface-kind base ids, resolved through `env`.
/// Shared by the non-generic path (`env = []`) and the GI-T2 mono path, where
/// `env` is the mono's (`T → i16`) so `IB<T> : IA<T>` links `IB$i16 → IA$i16`.
fn iface_base_ids(
    td: &TypeDecl,
    id: StructId,
    src: &str,
    t: &StructTable,
    env: &[(String, IrType)],
) -> Vec<StructId> {
    let _sg = crate::scope::enter_decl(td);
    let mut bvec = Vec::new();
    for b in &td.bases {
        if let IrType::Ref(bid) = lower_ty_env(b, src, t, env)
            && bid != id
            && is_interface(t, bid)
            && !bvec.contains(&bid)
        {
            bvec.push(bid);
        }
    }
    bvec
}

/// The per-interface slot body (GI-T2, Seam C): interface `td` registered at
/// `id`, its signatures resolved through `env`. For a non-generic interface
/// `id = by_name[name]` and `env = []`; for a generic-interface monomorph `id`
/// is the MINTED mono id and `env` the mono's, so `T GetVal()` becomes
/// `ret = i16` and the leading `this` is `Ref(mono_id)` (R1: a `Ref(template)`
/// or unresolved `T` here desyncs `itable_abi_matches`). Returns the direct
/// interface-base ids and the own slots `(name, sig, default symbol)`.
#[allow(clippy::type_complexity)]
fn iface_own_slots(
    td: &TypeDecl,
    id: StructId,
    src: &str,
    t: &StructTable,
    env: &[(String, IrType)],
) -> (Vec<StructId>, Vec<(String, MethodSig, Option<String>)>) {
    let _sg = crate::scope::enter_decl(td);
    // Base interfaces (`interface IB : IA`): only interface-kind bases.
    let bvec = iface_base_ids(td, id, src, t, env);
    let mut slots: Vec<(String, MethodSig, Option<String>)> = Vec::new();
    let _sg = crate::scope::enter_decl(td);
    for m in &td.members {
        if let Member::Method {
            return_ty,
            name,
            params,
            body,
            modifiers,
            generic_params,
            ..
        } = m
        {
            // Filter OUT static and generic interface methods: they stay on
            // the static/constraint path and must NOT consume slot indices.
            let is_static = modifiers
                .iter()
                .any(|(mo, _)| matches!(mo, Modifier::Static));
            if is_static || !generic_params.is_empty() {
                continue;
            }
            let nm = name.text(src).to_string();
            // Full this-leading MethodSig: `this : Ref(iface_id)`, then the
            // explicit params; ret/params via lower_ty_env (Func$-widened in
            // value positions, matching the class-method path).
            let mut ps = vec![IrType::Ref(id)];
            for p in params {
                ps.push(param_ir_ty(p, src, t, env));
            }
            let variadic = params
                .last()
                .filter(|p| matches!(p.modifier, Some((ParamModifier::Params, _))))
                .and_then(|p| pointer_elem_env(&p.ty, src, t, env));
            // A default (bodied) interface method carries a symbol so the
            // itable slot can resolve to it; an abstract (body-less) one has
            // no emitted symbol and dispatches only through the slot.
            let default_sym = if matches!(body, MethodBody::None) {
                None
            } else {
                Some(format!("{}{}", t.prefixes[id.0 as usize], nm))
            };
            let sig = MethodSig {
                // An abstract interface method's `full_name` is never emitted
                // (it dispatches only via the slot); a default's matches the
                // symbol IT-T6 will emit.
                full_name: default_sym
                    .clone()
                    .unwrap_or_else(|| format!("{}{}", t.prefixes[id.0 as usize], nm)),
                ret: lower_value_ty(return_ty, src, t, env),
                params: ps,
                is_instance: true,
                variadic,
                // Interface slot methods are non-generic and dispatched via
                // the vtable, not target-typed for inline-lambda args.
                param_fn_sigs: Vec::new(),
                defaults: Vec::new(),
            };
            slots.push((nm, sig, default_sym));
        }
    }
    (bvec, slots)
}

/// Transitively compose an interface's flattened method slots: base-interface
/// methods first (in base-list order, each base recursively composed), then the
/// interface's own slots. Memoized by id (mirrors `compose_vtable`). A method
/// name already contributed by a base is NOT re-added (the base slot is reused),
/// so `interface IB : IA` with its own override of an `IA` method keeps a single
/// slot.
fn compose_iface_members(id: StructId, own: &IfaceOwn, bases: &IfaceLinks, out: &mut IfaceComposed) {
    if out.contains_key(&id) {
        return;
    }
    // Insert a placeholder first to guard against cyclic interface bases.
    out.insert(id, (Vec::new(), Vec::new()));
    let mut methods: Vec<(String, MethodSig)> = Vec::new();
    let mut defaults: Vec<Option<String>> = Vec::new();
    if let Some(bvec) = bases.get(&id) {
        for &b in bvec {
            compose_iface_members(b, own, bases, out);
            let (bm, bd) = out.get(&b).cloned().unwrap_or_default();
            for ((bn, bs), bdf) in bm.into_iter().zip(bd) {
                if !methods.iter().any(|(n, _)| *n == bn) {
                    methods.push((bn, bs));
                    defaults.push(bdf);
                }
            }
        }
    }
    if let Some(slots) = own.get(&id) {
        for (nm, sig, df) in slots {
            if let Some(pos) = methods.iter().position(|(n, _)| n == nm) {
                // Own declaration overrides a base slot (keeps the same index).
                methods[pos].1 = sig.clone();
                defaults[pos] = df.clone();
            } else {
                methods.push((nm.clone(), sig.clone()));
                defaults.push(df.clone());
            }
        }
    }
    out.insert(id, (methods, defaults));
}

/// Route each **class**'s interface bases into `iface_bases[class]`, transitively
/// flattened (each interface base contributes its own transitive interface
/// bases first) and dedup'd in a deterministic order. A `Ref`-kind (class) base
/// is the single inheritance base (already recorded by the guarded loop in
/// `fill_members_at`) — not an iface base. **Value structs and interfaces
/// themselves are SKIPPED**: a value struct listing an interface base has no
/// `$header`/vtable (boxing is out of scope) and must not enter `iface_bases`.
///
/// Interface→interface base links (`interface IB : IA`) are needed for the
/// transitive flatten; they are derived from the AST here (`iface_links`),
/// keyed by interface id, so no extra `StructTable` field is required.
fn collect_iface_bases(files: &[SourceFile<'_>], monos: &MonoList<'_>, t: &mut StructTable) {
    // Per interface id: its direct interface-kind bases (from the AST), so a
    // class implementing `IB` drags in `IA` (`IB : IA`) transitively.
    let mut iface_links: IfaceLinks = HashMap::new();
    for f in files {
        collect_iface_links(&f.unit.items, f.src, t, &mut iface_links);
    }
    // GI-T2 (Seam C'): the class-side routing map needs the mono links too
    // (`IB$i16 → [IA$i16]`, template bases through the mono env), so a class
    // implementing `IB<int16>` also enumerates `IA$i16` in its `iface_bases`.
    // This map is distinct from the `imethods`-flatten one in
    // `fill_iface_members`; both are required.
    for (id, decl, decl_src, env) in monos {
        if decl.kind == TypeKind::Interface {
            iface_links.insert(*id, iface_base_ids(decl, *id, decl_src, t, env));
        }
    }
    for f in files {
        collect_iface_bases_items(&f.unit.items, f.src, t, &iface_links);
    }
    // N3 (generic class on a generic interface): a generic CLASS template is
    // skipped by the AST walk above (its bases mention unbound params). Each of
    // its class-kind monos resolves the template's bases through the mono's
    // own env instead, so `Box$i16` (from `class Box<U> : IFaceD<U>`) routes
    // `IFaceD<U>` to `IFaceD$i16` — the interface mono minted by the GI-T1
    // bases walk over the class mono.
    for (id, decl, decl_src, env) in monos {
        if decl.kind == TypeKind::Class {
            let flat = class_iface_flat(decl, *id, decl_src, t, env, &iface_links);
            t.iface_bases[id.0 as usize] = flat;
        }
    }
}

/// A class's transitively-flattened interface bases (base-first, dedup'd),
/// its declared bases resolved through `env` (`[]` for a non-generic class,
/// the mono env for a generic-class monomorph).
fn class_iface_flat(
    td: &TypeDecl,
    id: StructId,
    src: &str,
    t: &StructTable,
    env: &[(String, IrType)],
    links: &IfaceLinks,
) -> Vec<StructId> {
    let _sg = crate::scope::enter_decl(td);
    let mut flat: Vec<StructId> = Vec::new();
    for b in &td.bases {
        if let IrType::Ref(bid) = lower_ty_env(b, src, t, env)
            && bid != id
            && is_interface(t, bid)
        {
            add_iface_flat(bid, links, &mut flat);
        }
    }
    flat
}

/// Record each interface's direct interface-kind base ids (`interface IB : IA`).
fn collect_iface_links(items: &[Item], src: &str, t: &StructTable, links: &mut IfaceLinks) {
    for item in items {
        match item {
            Item::Namespace {
                body: Some(body), ..
            } => collect_iface_links(body, src, t, links),
            Item::Type(td) => collect_iface_links_type(td, src, t, links),
            _ => {}
        }
    }
}

fn collect_iface_links_type(td: &TypeDecl, src: &str, t: &StructTable, links: &mut IfaceLinks) {
    let _sg = crate::scope::enter_decl(td);
    if td.kind == TypeKind::Interface
        && td.generic_params.is_empty()
        && let Some(&id) = t.by_name.raw(&crate::scope::reg_name(td, src))
    {
        let mut bvec = Vec::new();
        for b in &td.bases {
            if let IrType::Ref(bid) = lower_ty_env(b, src, t, &[])
                && bid != id
                && is_interface(t, bid)
                && !bvec.contains(&bid)
            {
                bvec.push(bid);
            }
        }
        links.insert(id, bvec);
    }
    let _sg = crate::scope::enter_decl(td);
    for m in &td.members {
        if let Member::Nested(n) = m {
            collect_iface_links_type(n, src, t, links);
        }
    }
}

fn collect_iface_bases_items(items: &[Item], src: &str, t: &mut StructTable, links: &IfaceLinks) {
    for item in items {
        match item {
            Item::Namespace {
                body: Some(body), ..
            } => collect_iface_bases_items(body, src, t, links),
            Item::Type(td) => collect_iface_bases_type(td, src, t, links),
            _ => {}
        }
    }
}

fn collect_iface_bases_type(td: &TypeDecl, src: &str, t: &mut StructTable, links: &IfaceLinks) {
    let _sg = crate::scope::enter_decl(td);
    // Only classes get itable slots: value structs (boxing out of scope) and
    // interfaces themselves are skipped.
    if td.kind == TypeKind::Class
        && td.generic_params.is_empty()
        && let Some(&id) = t.by_name.raw(&crate::scope::reg_name(td, src))
    {
        t.iface_bases[id.0 as usize] = class_iface_flat(td, id, src, t, &[], links);
    }
    let _sg = crate::scope::enter_decl(td);
    for m in &td.members {
        if let Member::Nested(n) = m {
            collect_iface_bases_type(n, src, t, links);
        }
    }
}

/// Add interface `iid` and all its transitive interface bases to `flat`
/// (dedup'd, base-first): transitive bases first, then `iid` itself, so a class
/// implementing `IB : IA` orders `IA` before `IB`. Cycle-safe.
fn add_iface_flat(iid: StructId, links: &IfaceLinks, flat: &mut Vec<StructId>) {
    if flat.contains(&iid) {
        return;
    }
    if let Some(bvec) = links.get(&iid) {
        for &b in bvec {
            add_iface_flat(b, links, flat);
        }
    }
    if !flat.contains(&iid) {
        flat.push(iid);
    }
}

type MonoList<'a> = Vec<(StructId, &'a TypeDecl, &'a str, Vec<(String, IrType)>)>;

/// Generic type declarations indexed by name, each with its owning file's src.
// MX-T5: keyed by `(simple name, generic-param arity)`, not name alone — so two
// arities of the SAME name coexist (the corlib prelude declares both `Result<T>`
// and `Result<T, E>`). A name-only key (the old shape) made the second arity
// shadow the first under FIRST-WINS `or_insert`, so a `Result<int32>` use would
// resolve to the 2-param decl and bind only `T` (leaving `E` unbound) — which
// destabilized the monomorph fixpoint (the `monos2.is_empty()` assert). Arity is
// part of the resolution discriminator everywhere a use site looks a decl up
// (`record_inst` by `args.len()`, `index_gmethods_on_monos`/emission by the
// mono's `env.len()`).
type GenericDecls<'a> = HashMap<(String, usize), (&'a TypeDecl, &'a str)>;

/// Record the monomorphization a generic type reference demands (`Box<int>` →
/// register `Box$i64`), then recurse into its arguments and any wrapped type.
#[allow(clippy::too_many_arguments)] // recursive collector: threaded visitor state
fn use_in_type<'a>(
    ty: &AstType,
    src: &'a str,
    generics: &GenericDecls<'a>,
    gmethods: &GenMethodDecls<'a>,
    t: &mut StructTable,
    seen: &mut Vec<String>,
    monos: &mut MonoList<'a>,
    env: &[(String, IrType)],
) {
    if let AstType::Path { segments, .. } = ty
        && segments.len() == 1
        && !segments[0].args.is_empty()
    {
        record_inst(
            segments[0].name.text(src),
            &segments[0].args,
            src,
            generics,
            gmethods,
            t,
            seen,
            monos,
            env,
        );
    }
    if let AstType::Pointer { inner, .. } | AstType::Nullable { inner, .. } = ty {
        use_in_type(inner, src, generics, gmethods, t, seen, monos, env);
    }
    // N13: `T?` of a value type demands `Nullable<T>`.
    if let AstType::Nullable { inner, .. } = ty
        && nullable_wraps(lower_ty_env(inner, src, t, env))
    {
        record_inst("Nullable", std::slice::from_ref(&**inner), src, generics, gmethods, t, seen, monos, env);
    }
}

/// Register the monomorph a `Name<Args>` reference demands (`Box<int>` →
/// `Box$i64`) when `Name` is a known generic and it isn't already recorded,
/// then recurse into the type arguments for nested instantiations. Shared by
/// type-position (`use_in_type`) and expression-position (`collect_insts_expr`)
/// collection.
#[allow(clippy::too_many_arguments)] // recursive collector: threaded visitor state
fn record_inst<'a>(
    name: &str,
    args: &[AstType],
    src: &'a str,
    generics: &GenericDecls<'a>,
    gmethods: &GenMethodDecls<'a>,
    t: &mut StructTable,
    seen: &mut Vec<String>,
    monos: &mut MonoList<'a>,
    env: &[(String, IrType)],
) {
    // MX-T5: resolve the generic decl by (name, type-arg arity) so `Result<int32>`
    // (1 arg) finds `Result<T>` and `Result<int32, bool>` (2 args) finds
    // `Result<T, E>` — two arities of the same name coexist.
    let Some(&(decl, decl_src)) = generics.get(&(name.to_string(), args.len())) else {
        return;
    };
    // MX-T5: register any tuple shape that appears INSIDE a type arg (e.g.
    // `Result<(StringView, int64)>`) up front, so `lower_ty_env` below resolves it
    // to its `Struct(id)` rather than the `Ptr` fallback. `register_tuples` (step
    // 3b) only scans non-generic member signatures and does NOT recurse into
    // generic args, so a tuple that appears solely as a generic arg would be
    // unregistered during this pass-1 collection and lower to `Ptr` — but be
    // registered (→ `Struct`) by pass 2, producing a DIFFERENT mangle and a new
    // pass-2 type-mono that trips the `monos2.is_empty()` fixpoint assert. Pinning
    // the tuple here makes the arg lower identically in both passes.
    for a in args {
        register_tuple_type(a, src, t);
    }
    // Resolve the type args through the *caller's* env, so a nested `List<T>`
    // inside a `Stack<int32>` body resolves `T → int32` (→ `List$i32`), not the
    // `Ptr` fallback. This is what makes transitive monomorphization correct.
    let argtys: Vec<IrType> = args.iter().map(|a| lower_ty_env(a, src, t, env)).collect();
    let mangled = mangle_generic(name, &argtys);
    if !seen.iter().any(|s| s == &mangled) {
        seen.push(mangled.clone());
        let kind = struct_kind(decl).unwrap_or(StructKind::Value);
        let id = register_mono(t, &mangled, kind);
        let inst_env: Vec<(String, IrType)> = decl
            .generic_params
            .iter()
            .zip(&argtys)
            .map(|(gp, ty)| (gp.name.text(decl_src).to_string(), *ty))
            .collect();
        // Transitively collect the instantiations this mono's *own body* needs,
        // with its concrete env (so `Stack<int32>` drags in `List<int32>`).
        // The owner of a bare generic-method call inside a generic *template*
        // body is its monomorph — but owner-mono prefix resolution is deferred
        // to GM-B1 (collection order may not have the mono registered), so pass
        // `None` here: a bare call inside a generic body resolves via the
        // retained None bucket exactly as before.
        collect_insts_type(
            decl, decl_src, generics, gmethods, t, seen, monos, &inst_env, None,
        );
        monos.push((id, decl, decl_src, inst_env));
    }
    for a in args {
        use_in_type(a, src, generics, gmethods, t, seen, monos, env);
    }
}

/// Record the monomorph a generic-method call `Name<Args>(...)` demands under a
/// determined `owner`. Dedup is by presence in `gen_method_sigs` (no separate
/// seen-set needed). `owner` selects both the decl bucket and the mangled
/// symbol: `Some(id)` for a same-class/qualified call (decl lives on `id`),
/// `None` for a bare cross-class static (the retained fallback bucket).
#[allow(clippy::too_many_arguments)] // recursive collector: threaded visitor state
fn record_method_inst<'a>(
    name: &str,
    targs: &[AstType],
    src: &'a str,
    generics: &GenericDecls<'a>,
    gmethods: &GenMethodDecls<'a>,
    t: &mut StructTable,
    seen: &mut Vec<String>,
    monos: &mut MonoList<'a>,
    env: &[(String, IrType)],
    owner: Option<StructId>,
) {
    // Look up the `(owner, name)` bucket and pick the overload whose type-param
    // arity matches the call's type-args (mirrors `pick_overload`'s arity
    // discrimination; a single owner can carry same-named overloads).
    let Some(&(member, mdecl_src)) = gmethods.get(&(owner, name.to_string())).and_then(|v| {
        v.iter().find(|(m, _)| {
            matches!(m, Member::Method { generic_params, .. } if generic_params.len() == targs.len())
        })
    }) else {
        return;
    };
    let Member::Method {
        modifiers,
        attributes,
        ..
    } = member
    else {
        return;
    };
    // GM-A4 collection guards (generic-methods doc §1/§6). v1 deliberately does
    // NOT support certain generic-method shapes; recording a monomorph for them
    // would emit a *wrong* function (a `virtual`/`override` direct call that skips
    // dispatch, or a `[Comptime]` body that runs at runtime un-folded). Refuse to
    // record so no bad symbol is ever emitted — the call site already falls
    // through cleanly to a default value (no dangling call). `virtual`/`override`
    // additionally gets a loud declaration-level diagnostic in the analyze pass
    // (`check_generic_method_guards`); `[Comptime]`+generic stays a clean
    // documented no-garbage fallthrough here (it is legal Beef the corlib relies
    // on — only our v1 lowering can't instantiate-and-fold it).
    if modifiers
        .iter()
        .any(|(mo, _)| matches!(mo, Modifier::Virtual | Modifier::Override))
        || has_comptime_attr(attributes, mdecl_src)
    {
        return;
    }
    // Abstract-type-arg guard (doc §1, last bullet): a self/inner generic call
    // whose type-arg is an *unbound* type-parameter (`M<U>` where `U` is the
    // enclosing template's own parameter, not yet bound by a concrete `env`)
    // cannot be monomorphized here — it has no concrete type. Recording it would
    // mint a bogus `M$ptr` monomorph from the `Ptr` type-fallback. Refuse it; the
    // concrete monomorph (collected when `env` binds the parameter) records the
    // right symbol, and a concrete-arg self-call (`M<int32>`) is unaffected
    // because its arg is a registered/primitive type, never abstract.
    if targs.iter().any(|a| targ_is_abstract(a, src, t, env)) {
        return;
    }
    let argtys: Vec<IrType> = targs.iter().map(|a| lower_ty_env(a, src, t, env)).collect();
    record_method_inst_tys(name, argtys, generics, gmethods, t, seen, monos, env, owner);
}

/// The type-checked half of [`record_method_inst`]: record the monomorph of
/// generic method `name` (of `owner`) at concrete type arguments `argtys` —
/// spelled at the call (`M<int32>(…)`) or N8-inferred from its arguments.
#[allow(clippy::too_many_arguments)] // recursive collector: threaded visitor state
fn record_method_inst_tys<'a>(
    name: &str,
    argtys: Vec<IrType>,
    generics: &GenericDecls<'a>,
    gmethods: &GenMethodDecls<'a>,
    t: &mut StructTable,
    seen: &mut Vec<String>,
    monos: &mut MonoList<'a>,
    _env: &[(String, IrType)],
    owner: Option<StructId>,
) {
    let Some(&(member, mdecl_src)) = gmethods.get(&(owner, name.to_string())).and_then(|v| {
        v.iter().find(|(m, _)| {
            matches!(m, Member::Method { generic_params, .. } if generic_params.len() == argtys.len())
        })
    }) else {
        return;
    };
    let Member::Method {
        generic_params,
        params,
        return_ty,
        modifiers,
        attributes,
        body,
        ..
    } = member
    else {
        return;
    };
    if modifiers
        .iter()
        .any(|(mo, _)| matches!(mo, Modifier::Virtual | Modifier::Override))
        || has_comptime_attr(attributes, mdecl_src)
    {
        return;
    }
    if argtys.len() != generic_params.len() {
        return;
    }
    // The composite key's type-codes component plus the owner-mangled symbol
    // disambiguate same-named methods in different owners (fixes §107).
    let codes = type_codes(&argtys);
    let mangled = mangle_generic_method(owner, name, &argtys, t);
    let key: GenMKey = (owner, name.to_string(), codes);
    if t.gen_method_sigs.contains_key(&key) {
        return;
    }
    // The method's own type-parameter bindings (`R → int32`).
    let method_env: Vec<(String, IrType)> = generic_params
        .iter()
        .zip(&argtys)
        .map(|(gp, ty)| (gp.name.text(mdecl_src).to_string(), *ty))
        .collect();
    // GM-B1: when `owner` is itself a generic *type* monomorph (`List<int32>`),
    // its type-param bindings (`T → i32`) live in `t.monos` (a `MonoRecord`).
    // The method's emission env — and the env used to lower the method's sig
    // (params/return/variadic, e.g. `Map<R>`'s `function R(T) f` needs *both*
    // `T` and `R`) — is the OWNER mono's env followed by the method's own env.
    // A non-mono owner (a concrete class) contributes no bindings, so `env`
    // stays the method-only env (GM-A3a behaviour, byte-identical).
    let env: Vec<(String, IrType)> = match owner {
        Some(oid) => {
            let mut combined: Vec<(String, IrType)> = t
                .monos
                .iter()
                .find(|(id, _, _)| *id == oid)
                .map(|(_, _, e)| e.clone())
                .unwrap_or_default();
            combined.extend(method_env.iter().cloned());
            combined
        }
        None => method_env,
    };
    // N6: the generic types the method's signature names under its env
    // (`G<T>` in `static G<T> Mk<T>(T v)` → `G$i64`) are registered BEFORE the
    // signature is lowered, so the return/param types resolve to the monomorph
    // instead of the `Ptr` fallback.
    use_in_type(return_ty, mdecl_src, generics, gmethods, t, seen, monos, &env);
    for p in params {
        use_in_type(&p.ty, mdecl_src, generics, gmethods, t, seen, monos, &env);
    }
    // GM-A3a: an instance generic method (non-static, declared on a *concrete*
    // owner) takes a leading `this: Ref(owner)` and is dispatched with a real
    // receiver. A `None`-bucket entry (bare cross-class static) and a static
    // method stay receiver-less. The ABI here is the single source of truth the
    // call site (prepend `this` iff `is_instance`) and emission (`this_ty`) read.
    let is_static = modifiers
        .iter()
        .any(|(mo, _)| matches!(mo, Modifier::Static));
    let is_instance = owner.is_some() && !is_static;
    let mut psig: Vec<IrType> = Vec::with_capacity(params.len() + 1);
    if let (true, Some(oid)) = (is_instance, owner) {
        psig.push(IrType::Ref(oid));
    }
    // FV-T3: a `function R(P)` param of a *generic* method (e.g. `Map<T,R>`'s
    // `function R(T) f`) is a closure-carrying position, so it lowers to `$Func`
    // via `param_ir_ty`/`lower_value_ty` (delegate-gated). This is the call-site
    // coercion target that auto-wraps a non-capturing/method-ref `Ptr` arg and
    // no-op-coerces a capturing-lambda `Func$` arg — the §49 fix path.
    psig.extend(params.iter().map(|p| param_ir_ty(p, mdecl_src, t, &env)));
    // A trailing `params T[]` makes the call site pack overflow args into a `T[]`.
    let variadic = params
        .last()
        .filter(|p| matches!(p.modifier, Some((ParamModifier::Params, _))))
        .and_then(|p| pointer_elem_env(&p.ty, mdecl_src, t, &env));
    let ret = lower_value_ty(return_ty, mdecl_src, t, &env);
    // FV-T6b: parallel inner `(ret, ptys)` for each explicit `function R(P)`
    // param of the generic method (e.g. `Map<R>`'s `function R(T) f`), so an
    // inline-lambda arg at `xs.Map<int32>(x => …)` is target-typed from the
    // resolved monomorph sig. Indexed by explicit param (no leading `this`).
    let fn_param_sigs: Vec<Option<(IrType, Vec<IrType>)>> = params
        .iter()
        .map(|p| param_fn_sig(p, mdecl_src, t, &env))
        .collect();
    let fn_param_sigs = if fn_param_sigs.iter().any(|s| s.is_some()) {
        fn_param_sigs
    } else {
        Vec::new()
    };
    t.gen_method_sigs.insert(
        key,
        MethodSig {
            full_name: mangled.clone(),
            ret,
            params: psig,
            is_instance,
            variadic,
            param_fn_sigs: fn_param_sigs,
            defaults: Vec::new(),
        },
    );
    t.gen_method_monos.push(GenMethodMono {
        owner,
        sym: mangled,
        name: name.to_string(),
        env: env.clone(),
    });
    // N6: and the instantiations its BODY needs under the same env (a local
    // `G<T> g` / a nested generic call `Other<T>(…)`), after the sig is
    // recorded so a self-recursive call dedups.
    if let MethodBody::Block(b) = body {
        let mut locals = param_locals(params, mdecl_src, t, &env);
        collect_insts_stmt(b, mdecl_src, generics, gmethods, t, seen, monos, &env, owner, &mut locals);
    }
}

/// Whether a generic-method call's type-argument is an **abstract** (unbound)
/// type parameter — a bare single-segment name that is neither bound by the
/// current monomorph `env`, nor a registered type, nor an int-/payload-enum,
/// nor a primitive keyword. Such an arg can only be the enclosing template's own
/// type parameter (`M<U>` inside `M<T>`), which has no concrete type at this
/// collection point. A concrete arg (`int32`, a registered class, a bound `T`)
/// is never abstract, so the supported concrete-arg self-call keeps working.
/// A compound type (`List<U>`, `U*`, `(U, int)`) is treated as concrete here —
/// it lowers to a registered mono / pointer / tuple, not a bare `Ptr` fallback.
fn targ_is_abstract(targ: &AstType, src: &str, t: &StructTable, env: &[(String, IrType)]) -> bool {
    let AstType::Path { segments, .. } = targ else {
        return false;
    };
    if segments.len() != 1 || !segments[0].args.is_empty() {
        return false;
    }
    let name = segments[0].name.text(src);
    // Bound by the current monomorph env, or a registered/enum/primitive type ⇒
    // concrete. Otherwise it is a free identifier — an unbound type parameter.
    let bound = env.iter().any(|(n, _)| n == name);
    let registered = t.by_name.contains_key(name)
        || t.enums.contains_key(name)
        || t.payload_enums.contains_key(name);
    !bound && !registered && !is_primitive_name(name)
}

/// Whether `name` is a built-in primitive type keyword (mirrors `primitive`).
fn is_primitive_name(name: &str) -> bool {
    matches!(
        name,
        "void"
            | "bool"
            | "int"
            | "int64"
            | "intptr"
            | "int8"
            | "int16"
            | "int32"
            | "uint"
            | "uint64"
            | "uintptr"
            | "uint8"
            | "char8"
            | "uint16"
            | "char16"
            | "uint32"
            | "char32"
            | "float"
            | "double"
    )
}

#[allow(clippy::too_many_arguments)] // recursive collector: threaded visitor state
fn collect_insts_items<'a>(
    items: &'a [Item],
    src: &'a str,
    generics: &GenericDecls<'a>,
    gmethods: &GenMethodDecls<'a>,
    t: &mut StructTable,
    seen: &mut Vec<String>,
    monos: &mut MonoList<'a>,
    env: &[(String, IrType)],
) {
    for item in items {
        match item {
            Item::Namespace {
                body: Some(body), ..
            } => collect_insts_items(body, src, generics, gmethods, t, seen, monos, env),
            Item::Type(td) => {
                // Owner identity for bare same-class generic-method calls inside
                // this type's bodies: the registered id of the enclosing type
                // (`None` for an unregistered type — e.g. a generic template).
                let cur_owner = t.by_name.raw(&crate::scope::reg_name(td, src)).copied();
                collect_insts_type(td, src, generics, gmethods, t, seen, monos, env, cur_owner);
            }
            _ => {}
        }
    }
}

#[allow(clippy::too_many_arguments)] // recursive collector: threaded visitor state
fn collect_insts_type<'a>(
    td: &'a TypeDecl,
    src: &'a str,
    generics: &GenericDecls<'a>,
    gmethods: &GenMethodDecls<'a>,
    t: &mut StructTable,
    seen: &mut Vec<String>,
    monos: &mut MonoList<'a>,
    env: &[(String, IrType)],
    cur_owner: Option<StructId>,
) {
    let _sg = crate::scope::enter_decl(td);
    // GI-T1 (Seam B): a type-arg-bearing base (`class ClassD : IFaceD<int16>`)
    // requests its monomorph here, in pass 1, so the interface mono id exists
    // before the member fill and the `monos2.is_empty()` fixpoint holds.
    for b in &td.bases {
        use_in_type(b, src, generics, gmethods, t, seen, monos, env);
    }
    let _sg = crate::scope::enter_decl(td);
    for m in &td.members {
        match m {
            Member::Field { ty, .. } => {
                use_in_type(ty, src, generics, gmethods, t, seen, monos, env)
            }
            Member::Method {
                params,
                return_ty,
                body,
                ..
            } => {
                use_in_type(return_ty, src, generics, gmethods, t, seen, monos, env);
                for p in params {
                    use_in_type(&p.ty, src, generics, gmethods, t, seen, monos, env);
                }
                if let MethodBody::Block(s) = body {
                    let mut locals = param_locals(params, src, t, env);
                    collect_insts_stmt(
                        s, src, generics, gmethods, t, seen, monos, env, cur_owner, &mut locals,
                    );
                } else if let MethodBody::Expr(e) = body {
                    // N14: an `=> expr` body demands instantiations too.
                    let mut locals = param_locals(params, src, t, env);
                    let s = Stmt::Expr { span: e.span(), expr: e.clone() };
                    collect_insts_stmt(
                        &s, src, generics, gmethods, t, seen, monos, env, cur_owner, &mut locals,
                    );
                }
            }
            Member::Constructor { params, body, .. } => {
                for p in params {
                    use_in_type(&p.ty, src, generics, gmethods, t, seen, monos, env);
                }
                if let MethodBody::Block(s) = body {
                    let mut locals = param_locals(params, src, t, env);
                    collect_insts_stmt(
                        s, src, generics, gmethods, t, seen, monos, env, cur_owner, &mut locals,
                    );
                }
            }
            // N6: a property's type and accessor bodies demand instantiations
            // too (`KeyValuePair<K, V> Current { get { … } }` in a generic
            // enumerator → `KeyValuePair$i32i32`).
            Member::Property { ty, accessors, index_params, .. } => {
                use_in_type(ty, src, generics, gmethods, t, seen, monos, env);
                for p in index_params {
                    use_in_type(&p.ty, src, generics, gmethods, t, seen, monos, env);
                }
                for acc in accessors {
                    if let MethodBody::Block(s) = &acc.body {
                        let mut locals = param_locals(index_params, src, t, env);
                        collect_insts_stmt(
                            s, src, generics, gmethods, t, seen, monos, env, cur_owner, &mut locals,
                        );
                    }
                }
            }
            Member::Nested(n) => {
                // A nested type is its own enclosing owner for its bodies.
                let nested_owner = t.by_name.raw(&crate::scope::reg_name(n, src)).copied();
                collect_insts_type(
                    n,
                    src,
                    generics,
                    gmethods,
                    t,
                    seen,
                    monos,
                    env,
                    nested_owner,
                );
            }
            _ => {}
        }
    }
}

/// Seed the collector's `locals` type scope from a method/ctor's parameters
/// (GM-A3a). Each named param contributes `(name, declared IR type)`, resolved
/// through the monomorph `env` exactly as `lower_method` binds it — so the
/// collector resolves an instance-call receiver to the same `StructId` the live
/// `Lowerer` scope will (R4). `ref`/`out` params bind to the pointee value type
/// (mirroring `lower_method`), and unnamed (`this`/discard) params are skipped.
fn param_locals(
    params: &[AstParam],
    src: &str,
    t: &StructTable,
    env: &[(String, IrType)],
) -> Vec<(String, IrType)> {
    params
        .iter()
        .filter_map(|p| {
            let nm = p.name?;
            Some((nm.text(src).to_string(), lower_ty_env(&p.ty, src, t, env)))
        })
        .collect()
}

/// Walk statement bodies for generic instantiations in local-declaration types
/// (`Box<int> b;`). Expression-position instantiations (`new Box<int>()`) arrive
/// with the generic *class* slice.
///
/// `locals` is the GM-A3a type scope (params + explicitly-typed `Stmt::Local`s)
/// used to resolve an instance generic-method call's receiver owner; blocks
/// truncate it back to entry length on exit (lexical scoping).
#[allow(clippy::too_many_arguments)] // recursive collector: threaded visitor state
fn collect_insts_stmt<'a>(
    stmt: &Stmt,
    src: &'a str,
    generics: &GenericDecls<'a>,
    gmethods: &GenMethodDecls<'a>,
    t: &mut StructTable,
    seen: &mut Vec<String>,
    monos: &mut MonoList<'a>,
    env: &[(String, IrType)],
    cur_owner: Option<StructId>,
    locals: &mut Vec<(String, IrType)>,
) {
    match stmt {
        Stmt::Block { stmts, .. } => {
            // A nested block introduces its own scope: record its locals, then
            // truncate them off on exit so they don't leak to siblings.
            let mark = locals.len();
            for s in stmts {
                collect_insts_stmt(
                    s, src, generics, gmethods, t, seen, monos, env, cur_owner, locals,
                );
            }
            locals.truncate(mark);
        }
        Stmt::Local { ty, name, init, .. } => {
            if let Some(ty) = ty {
                use_in_type(ty, src, generics, gmethods, t, seen, monos, env);
                // Record an explicitly-typed local so an instance generic call on
                // it resolves its owner (GM-A3a). `var`/inferred locals (no `ty`)
                // are deliberately *not* recorded — a receiver they back is a
                // diagnosed shape, never silently mis-owned (doc §3.4).
                locals.push((name.text(src).to_string(), lower_ty_env(ty, src, t, env)));
            } else if let Some(e) = init {
                // N8: a `var`/`let` local whose initializer the shallow
                // inference typing can type (a literal, another local, a
                // cast) — so `Max(v, 4)` on it infers as the call site does.
                let lookup = |n: &str| locals.iter().rev().find(|(ln, _)| ln == n).map(|(_, ty)| *ty);
                if let Some(ty) = infer_arg_ty(e, src, t, env, &lookup) {
                    locals.push((name.text(src).to_string(), ty));
                }
            }
            if let Some(e) = init {
                collect_insts_expr(
                    e, src, generics, gmethods, t, seen, monos, env, cur_owner, locals,
                );
            }
        }
        Stmt::Locals { decls, .. } => {
            for d in decls {
                collect_insts_stmt(
                    d, src, generics, gmethods, t, seen, monos, env, cur_owner, locals,
                );
            }
        }
        Stmt::Expr { expr, .. } => collect_insts_expr(
            expr, src, generics, gmethods, t, seen, monos, env, cur_owner, locals,
        ),
        Stmt::Return { value: Some(e), .. } => collect_insts_expr(
            e, src, generics, gmethods, t, seen, monos, env, cur_owner, locals,
        ),
        Stmt::If {
            cond, then, els, ..
        } => {
            collect_insts_expr(
                cond, src, generics, gmethods, t, seen, monos, env, cur_owner, locals,
            );
            collect_insts_stmt(
                then, src, generics, gmethods, t, seen, monos, env, cur_owner, locals,
            );
            if let Some(e) = els {
                collect_insts_stmt(
                    e, src, generics, gmethods, t, seen, monos, env, cur_owner, locals,
                );
            }
        }
        Stmt::While { cond, body, .. } | Stmt::DoWhile { body, cond, .. } => {
            collect_insts_expr(
                cond, src, generics, gmethods, t, seen, monos, env, cur_owner, locals,
            );
            collect_insts_stmt(
                body, src, generics, gmethods, t, seen, monos, env, cur_owner, locals,
            );
        }
        Stmt::ForEach { iter, body, .. } => {
            collect_insts_expr(
                iter, src, generics, gmethods, t, seen, monos, env, cur_owner, locals,
            );
            collect_insts_stmt(
                body, src, generics, gmethods, t, seen, monos, env, cur_owner, locals,
            );
        }
        Stmt::Defer { body, .. } => collect_insts_stmt(
            body, src, generics, gmethods, t, seen, monos, env, cur_owner, locals,
        ),
        // IT-T2 (R8): collect monomorph instantiations from a yielded expression
        // (a `new List<…>()`, a generic call, etc.) exactly as `Stmt::Return`'s
        // value is collected — so if a raw `yield return f<int32>(x)` ever reaches
        // this walk (the brief pre-rewrite window), its `List<…>`/`f$int32`
        // instantiations are still recorded. `yield break;` carries no expression.
        Stmt::YieldReturn { value, .. } => collect_insts_expr(
            value, src, generics, gmethods, t, seen, monos, env, cur_owner, locals,
        ),
        Stmt::YieldBreak { .. } => {}
        Stmt::For {
            init,
            init_extra,
            cond,
            update,
            update_extra,
            body,
            ..
        } => {
            let mark = locals.len();
            if let Some(i) = init {
                collect_insts_stmt(
                    i, src, generics, gmethods, t, seen, monos, env, cur_owner, locals,
                );
            }
            for s in init_extra {
                collect_insts_stmt(
                    s, src, generics, gmethods, t, seen, monos, env, cur_owner, locals,
                );
            }
            if let Some(c) = cond {
                collect_insts_expr(
                    c, src, generics, gmethods, t, seen, monos, env, cur_owner, locals,
                );
            }
            if let Some(u) = update {
                collect_insts_expr(
                    u, src, generics, gmethods, t, seen, monos, env, cur_owner, locals,
                );
            }
            for u in update_extra {
                collect_insts_expr(
                    u, src, generics, gmethods, t, seen, monos, env, cur_owner, locals,
                );
            }
            collect_insts_stmt(
                body, src, generics, gmethods, t, seen, monos, env, cur_owner, locals,
            );
            locals.truncate(mark);
        }
        _ => {}
    }
}

/// Record the generic-type/method monomorphs a `base<args>` call form demands
/// (factored out of `collect_insts_expr`'s `Expr::Generic` arm so the MX-T1
/// `Expr::MixinCall { type_args, .. }` form — which carries the same `(base,
/// args)` shape — reproduces the identical recording). `base` is the callee
/// (`Ident` for a bare/qualified-static call, `Member` for an instance/qualified
/// call); `args` are the generic type args.
#[allow(clippy::too_many_arguments)] // recursive collector: threaded visitor state
fn collect_insts_gen_call<'a>(
    base: &Expr,
    args: &[AstType],
    src: &'a str,
    generics: &GenericDecls<'a>,
    gmethods: &GenMethodDecls<'a>,
    t: &mut StructTable,
    seen: &mut Vec<String>,
    monos: &mut MonoList<'a>,
    env: &[(String, IrType)],
    cur_owner: Option<StructId>,
    locals: &mut Vec<(String, IrType)>,
) {
    if let Expr::Ident(s) = base {
        let name = s.text(src);
        record_inst(name, args, src, generics, gmethods, t, seen, monos, env);
        // Bare `M<T>(x)`: owner = the enclosing type if it declares `M`,
        // else `None` (the retained bare-cross-class static bucket — e.g.
        // `list_hof.bf`'s `Map`/`Filter`/`Fold`). Must match the call
        // site's rule exactly (see `bare_gen_owner`).
        let owner = bare_gen_owner(cur_owner, name, gmethods);
        record_method_inst(name, args, src, generics, gmethods, t, seen, monos, env, owner);
    } else if let Expr::Member { name, base: mbase, .. } = base {
        let mname = name.text(src);
        // First try a *qualified static* call `Type.Method<Args>(…)`: the
        // receiver names a registered type. Otherwise treat it as an
        // *instance* call `recv.Method<Args>(…)` and resolve the receiver's
        // concrete-owner `StructId` from the same shapes the call site's
        // `struct_base` resolves (declared local/param, `this`,
        // `this`-field, `new T()`) — R4: identical owner rule both passes.
        let owner = if let Some(id) = qualified_gen_owner(mbase, src, t) {
            Some(id)
        } else {
            let lookup = |n: &str| locals.iter().find(|(ln, _)| ln == n).map(|(_, ty)| *ty);
            instance_recv_owner(mbase, src, &lookup, cur_owner, env, t)
        };
        // A `Member`-base call is *qualified-static* or *instance* — it is
        // never a bare-cross-class `None`-bucket call. So record ONLY when
        // the owner resolves to a concrete type; an unsupported instance
        // receiver (`var` local, call-return, …) records NOTHING — a clean
        // diagnosis (no `None`-bucket static mono, no dangling symbol),
        // matching the call site, which emits no call for that shape.
        if let Some(owner) = owner {
            record_method_inst(mname, args, src, generics, gmethods, t, seen, monos, env, Some(owner));
        }
        collect_insts_expr(
            mbase, src, generics, gmethods, t, seen, monos, env, cur_owner, locals,
        );
    }
}

/// Walk an expression for generic instantiations in expression position —
/// chiefly `new Name<Args>(…)` (where the `Name<Args>` is an `Expr::Generic`),
/// so an instantiation reaches monomorphization even without a typed local.
#[allow(clippy::too_many_arguments)] // recursive collector: threaded visitor state
fn collect_insts_expr<'a>(
    e: &Expr,
    src: &'a str,
    generics: &GenericDecls<'a>,
    gmethods: &GenMethodDecls<'a>,
    t: &mut StructTable,
    seen: &mut Vec<String>,
    monos: &mut MonoList<'a>,
    env: &[(String, IrType)],
    cur_owner: Option<StructId>,
    locals: &mut Vec<(String, IrType)>,
) {
    match e {
        Expr::Generic { base, args, .. } => {
            collect_insts_gen_call(
                base, args, src, generics, gmethods, t, seen, monos, env, cur_owner, locals,
            );
        }
        // A mixin call `Name!(args)` / `Name!<T>(args)` (MX-T1). MX-T1 does NOT
        // expand mixins, so for the collector this must behave EXACTLY as the
        // pre-MX-T1 shapes it replaced: `Name!(args)` was an `Expr::Call`
        // (recurse callee + args); `Name!<T>(args)` was a
        // `Call { callee: Generic{base, args: T}, args }` (the generic-call
        // recording on `(base, T)` plus the arg walk). Reproduce both so the
        // same generic-type/method monomorphs are demanded and no symbol dangles
        // (R7 — keeps `Mixins.bf`/`VarArgs.bf` verify-clean).
        Expr::MixinCall {
            callee,
            type_args,
            args,
            ..
        } => {
            if type_args.is_empty() {
                collect_insts_expr(
                    callee, src, generics, gmethods, t, seen, monos, env, cur_owner, locals,
                );
            } else {
                collect_insts_gen_call(
                    callee, type_args, src, generics, gmethods, t, seen, monos, env, cur_owner,
                    locals,
                );
            }
            for a in args {
                collect_insts_expr(
                    a, src, generics, gmethods, t, seen, monos, env, cur_owner, locals,
                );
            }
        }
        Expr::Paren { inner, .. } => collect_insts_expr(
            inner, src, generics, gmethods, t, seen, monos, env, cur_owner, locals,
        ),
        // `sizeof(List<int>)` instantiates the type it names.
        Expr::SizeOf { ty, .. } => use_in_type(ty, src, generics, gmethods, t, seen, monos, env),
        Expr::Unary { operand, .. }
        | Expr::PostInc { operand, .. }
        | Expr::PostDec { operand, .. }
        | Expr::Prefix { operand, .. } => collect_insts_expr(
            operand, src, generics, gmethods, t, seen, monos, env, cur_owner, locals,
        ),
        Expr::Member { base, .. } => collect_insts_expr(
            base, src, generics, gmethods, t, seen, monos, env, cur_owner, locals,
        ),
        Expr::Binary { lhs, rhs, .. } => {
            collect_insts_expr(
                lhs, src, generics, gmethods, t, seen, monos, env, cur_owner, locals,
            );
            collect_insts_expr(
                rhs, src, generics, gmethods, t, seen, monos, env, cur_owner, locals,
            );
        }
        Expr::Assign { target, value, .. } => {
            collect_insts_expr(
                target, src, generics, gmethods, t, seen, monos, env, cur_owner, locals,
            );
            collect_insts_expr(
                value, src, generics, gmethods, t, seen, monos, env, cur_owner, locals,
            );
        }
        Expr::Ternary {
            cond, then, els, ..
        } => {
            collect_insts_expr(
                cond, src, generics, gmethods, t, seen, monos, env, cur_owner, locals,
            );
            collect_insts_expr(
                then, src, generics, gmethods, t, seen, monos, env, cur_owner, locals,
            );
            collect_insts_expr(
                els, src, generics, gmethods, t, seen, monos, env, cur_owner, locals,
            );
        }
        Expr::Call { callee, args, .. }
        | Expr::Index {
            base: callee, args, ..
        } => {
            // N8: `Max(a, b)` — a generic method called without type
            // arguments: infer them from the value arguments (the call site
            // runs the same `infer_targs`) and record that monomorph.
            if let Expr::Call { .. } = e
                && let Some(name) = generic_callee_name(callee, src)
                && t.gen_shapes.contains_key(name)
            {
                let this_ty = cur_owner
                    .filter(|id| matches!(t.kinds[id.0 as usize], StructKind::Ref))
                    .map(IrType::Ref);
                let lookup = |n: &str| {
                    if n == "this" {
                        return this_ty;
                    }
                    locals.iter().rev().find(|(ln, _)| ln == n).map(|(_, ty)| *ty)
                };
                if let Some(tys) = infer_targs(name, args, src, t, env, &lookup) {
                    match &**callee {
                        Expr::Ident(_) => {
                            let owner = bare_gen_owner(cur_owner, name, gmethods);
                            record_method_inst_tys(name, tys, generics, gmethods, t, seen, monos, env, owner);
                        }
                        Expr::Member { base: mbase, .. } => {
                            let owner = if let Some(id) = qualified_gen_owner(mbase, src, t) {
                                Some(id)
                            } else {
                                instance_recv_owner(mbase, src, &lookup, cur_owner, env, t)
                            };
                            if let Some(owner) = owner {
                                record_method_inst_tys(name, tys, generics, gmethods, t, seen, monos, env, Some(owner));
                            }
                        }
                        _ => {}
                    }
                }
            }
            collect_insts_expr(
                callee, src, generics, gmethods, t, seen, monos, env, cur_owner, locals,
            );
            for a in args {
                collect_insts_expr(
                    a, src, generics, gmethods, t, seen, monos, env, cur_owner, locals,
                );
            }
        }
        // TA-7 collection recursion (§6 monomorphization, R4 collector/lowering
        // lockstep): a target-typed dot-form ARGUMENT body can name a generic use
        // referenced nowhere else (e.g. `M(.{ items = new List<float>() })` or a
        // `.( Identity<int>(3) )` — though the latter's `.(args)` is a
        // `Call(DotIdent)` already walked by the arm above). Because TA-7's
        // `lower_generic_call` (and the other call sites) will LOWER those
        // sub-expressions when it back-fills the pending arg, the collector MUST
        // walk them too, or the mono is never emitted (a dangling symbol → a
        // verify/link error). The collector is independent of the two-phase split,
        // so we just add the missing structural arms:
        //   - `.{ … }` (`Initializer`): walk the base AND every entry expression.
        //   - `(a, b)` (`Tuple`): walk every element.
        // (`.Case` is a bare `DotIdent` with no sub-exprs; `.(args)`/`.Case(args)`
        // are `Call(DotIdent)`, already covered above.)
        Expr::Initializer { base, entries, .. } => {
            collect_insts_expr(
                base, src, generics, gmethods, t, seen, monos, env, cur_owner, locals,
            );
            for entry in entries {
                collect_insts_expr(
                    entry, src, generics, gmethods, t, seen, monos, env, cur_owner, locals,
                );
            }
        }
        Expr::Tuple { elems, .. } => {
            for elem in elems {
                collect_insts_expr(
                    elem, src, generics, gmethods, t, seen, monos, env, cur_owner, locals,
                );
            }
        }
        _ => {}
    }
}

/// Owner of a *bare* generic-method call `M<…>(…)` named `name`, evaluated
/// inside a type whose id is `cur_owner`. Returns `Some(cur_owner)` iff that
/// type declares a generic method `name` (a same-class call); otherwise `None`
/// — the retained bare-cross-class static bucket (e.g. `Map`/`Filter`/`Fold`
/// called bare from `Program.Main`). This rule MUST be identical at the call
/// site (`Lowerer`'s `Expr::Generic` branch) so collection and lowering resolve
/// the same owner and never produce a dangling symbol.
fn bare_gen_owner(
    cur_owner: Option<StructId>,
    name: &str,
    gmethods: &GenMethodDecls,
) -> Option<StructId> {
    match cur_owner {
        Some(id) if gmethods.contains_key(&(Some(id), name.to_string())) => Some(id),
        _ => None,
    }
}

/// Owner of a *qualified* generic-method call `Base.M<…>(…)`: `Some(id)` when
/// `base` is a bare identifier naming a registered type (a static call), else
/// `None`. Instance receivers (`obj.M<…>`) are GM-A3 territory and fall back to
/// the `None` bucket here. Kept in lockstep with the call site.
fn qualified_gen_owner(base: &Expr, src: &str, t: &StructTable) -> Option<StructId> {
    match base {
        Expr::Ident(s) => t.by_name.get(s.text(src)).copied(),
        _ => None,
    }
}

/// Resolve the *static-type* owner `StructId` of an **instance** generic-method
/// call receiver `recv` — for exactly the v1-supported receiver shapes (doc
/// §3.3/§3.4): a declared-typed local/param, `this`, a simple field of a
/// resolvable receiver, `new T()`/`new T<Args>()`, and `(parenthesized)` forms.
///
/// **R4 — owner-skew avoidance:** this single pure resolver is the authoritative
/// owner rule, used by BOTH the collector (`collect_insts_expr`, via a closure
/// over its explicit `locals` scope) AND the call site (the `Expr::Generic`
/// branch, via a closure over the live `Lowerer` scope). Because both passes run
/// the identical match here, they always resolve the same owner; any receiver
/// this returns `None` for is a *diagnosed* shape (the call site emits no
/// dangling call, the collector records nothing), never a divergence.
///
/// `lookup_local` resolves a bare name to its IR type (the scope's view of
/// locals/params); `this_owner` is the enclosing type's id; `env` resolves a
/// generic `new T<Args>()` through the current monomorph bindings.
fn instance_recv_owner(
    recv: &Expr,
    src: &str,
    lookup_local: &dyn Fn(&str) -> Option<IrType>,
    this_owner: Option<StructId>,
    env: &[(String, IrType)],
    t: &StructTable,
) -> Option<StructId> {
    let id_of = |ty: IrType| match ty {
        IrType::Struct(id) | IrType::Ref(id) => Some(id),
        _ => None,
    };
    match recv {
        Expr::Paren { inner, .. } => {
            instance_recv_owner(inner, src, lookup_local, this_owner, env, t)
        }
        // `this` → the enclosing type.
        Expr::This(_) => this_owner,
        // A declared-typed local/param naming a class/struct.
        Expr::Ident(s) => id_of(lookup_local(s.text(src))?),
        // A simple field of a resolvable receiver (`this.f`, `local.f`, …).
        Expr::Member { base, name, .. } => {
            let owner = instance_recv_owner(base, src, lookup_local, this_owner, env, t)?;
            let fname = name.text(src);
            let fidx = t.defs[owner.0 as usize]
                .fields
                .iter()
                .position(|f| f.name == fname)?;
            id_of(t.defs[owner.0 as usize].fields[fidx].ty)
        }
        // `new T()` / `new T<Args>()` — resolve the constructed class.
        Expr::Prefix {
            kw: PrefixKw::New | PrefixKw::Scope,
            operand,
            ..
        } => {
            if let Some((name, args)) = generic_new_parts(operand, src) {
                let argtys: Vec<IrType> =
                    args.iter().map(|a| lower_ty_env(a, src, t, env)).collect();
                let mangled = mangle_generic(name, &argtys);
                if let Some(ty) = t.ty_of(&mangled) {
                    return id_of(ty);
                }
            }
            let name = ctor_class_name(operand, src)?;
            id_of(t.ty_of(name)?)
        }
        _ => None,
    }
}

/// N14: the value of an enum case's `= expr`: integer and char literals,
/// earlier cases of the same enum by name, parentheses, casts, unary `- + ~`
/// and the integer binary operators. `None` for anything else.
fn enum_case_const(e: &Expr, src: &str, cases: Option<&HashMap<String, i64>>) -> Option<i64> {
    let ev = |x: &Expr| enum_case_const(x, src, cases);
    Some(match e {
        Expr::Int(s) => parse_int(s.text(src)) as i64,
        Expr::Char(s) => decode_char_literal(s.text(src)) as i64,
        Expr::Paren { inner, .. } => ev(inner)?,
        Expr::Cast { operand, .. } => ev(operand)?,
        Expr::Ident(s) => *cases?.get(s.text(src))?,
        Expr::Member { base, name, .. } if name.text(src) == "Underlying" => ev(base)?,
        Expr::Unary { op: UnOp::Neg, operand, .. } => ev(operand)?.wrapping_neg(),
        Expr::Unary { op: UnOp::Pos, operand, .. } => ev(operand)?,
        Expr::Unary { op: UnOp::BitNot, operand, .. } => !ev(operand)?,
        Expr::Binary { op, lhs, rhs, .. } => {
            let (a, b) = (ev(lhs)?, ev(rhs)?);
            match op {
                AstBin::Add => a.wrapping_add(b),
                AstBin::Sub => a.wrapping_sub(b),
                AstBin::Mul => a.wrapping_mul(b),
                AstBin::Div if b != 0 => a.wrapping_div(b),
                AstBin::Mod if b != 0 => a.wrapping_rem(b),
                AstBin::Shl => a.wrapping_shl(b as u32),
                AstBin::Shr => a.wrapping_shr(b as u32),
                AstBin::BitAnd => a & b,
                AstBin::BitOr => a | b,
                AstBin::BitXor => a ^ b,
                _ => return None,
            }
        }
        _ => return None,
    })
}

/// N14: `Enum.GetMaxValue<E>` / `GetMinValue<E>` / `GetCount<E>` naming an
/// int-backed enum `E`: `(E, method name)`.
fn enum_intrinsic_call<'s>(callee: &Expr, src: &'s str, structs: &StructTable) -> Option<(String, &'s str)> {
    let Expr::Generic { base, args, .. } = callee else { return None };
    let Expr::Member { base: owner, name, .. } = &**base else { return None };
    let Expr::Ident(o) = &**owner else { return None };
    let which = name.text(src);
    if o.text(src) != "Enum" || args.len() != 1 || !matches!(which, "GetMaxValue" | "GetMinValue" | "GetCount") {
        return None;
    }
    let AstType::Path { segments, .. } = &args[0] else { return None };
    let en = segments.last()?.name.text(src);
    structs.enums.contains_key(en).then(|| (en.to_string(), which))
}

/// N6: the placeholder a generic delegate template binds its `i`th type
/// parameter to (an integer width no real type has).
fn delegate_tparam(i: usize) -> IrType {
    IrType::Int { bits: 0xF000 + i as u16, signed: false }
}

/// N4/DE-T1: register every arity-0 `delegate R Name(params);` (top level or in
/// a namespace) into `delegate_sigs`; N6: a generic one into
/// `gen_delegate_sigs` as a placeholder template.
fn register_delegates(items: &[Item], src: &str, t: &mut StructTable) {
    for item in items {
        match item {
            Item::Namespace {
                body: Some(body), ..
            } => register_delegates(body, src, t),
            Item::Delegate {
                return_ty,
                name,
                generic_params,
                params,
                ..
            } if !generic_params.is_empty() => {
                let env: Vec<(String, IrType)> = generic_params
                    .iter()
                    .enumerate()
                    .map(|(i, g)| (g.name.text(src).to_string(), delegate_tparam(i)))
                    .collect();
                let ret = lower_value_ty(return_ty, src, t, &env);
                let ptys = params.iter().map(|p| lower_value_ty(&p.ty, src, t, &env)).collect();
                t.gen_delegate_sigs.insert((name.text(src).to_string(), generic_params.len()), (ret, ptys));
            }
            Item::Delegate {
                return_ty,
                name,
                generic_params,
                params,
                ..
            } if generic_params.is_empty() => {
                let env: TyEnv = &[];
                let ret = lower_value_ty(return_ty, src, t, env);
                let ptys = params
                    .iter()
                    .map(|p| lower_value_ty(&p.ty, src, t, env))
                    .collect();
                t.delegate_sigs.insert(name.text(src).to_string(), (ret, ptys));
            }
            _ => {}
        }
    }
}

/// N4/DE-T1: the signature of a named concrete delegate type, if `ty` is one;
/// N6: or of a generic delegate instantiation (`Func<T, bool>`, its args
/// resolved through `env`).
fn delegate_sig_of(ty: &AstType, src: &str, structs: &StructTable, env: TyEnv) -> Option<(IrType, Vec<IrType>)> {
    match ty {
        AstType::Path { segments, .. } if segments.len() == 1 && segments[0].args.is_empty() => {
            structs.delegate_sigs.get(segments[0].name.text(src)).cloned()
        }
        // N14: `Outer<A>.Dlg` names a delegate declared in a type: it was
        // hoisted as `Dlg<…outer params…>`, so every segment's args count.
        AstType::Path { segments, .. } if !segments.is_empty() => {
            let seg = segments.last()?;
            let all: Vec<&AstType> = segments.iter().flat_map(|s| s.args.iter()).collect();
            if all.is_empty() {
                return structs.delegate_sigs.get(seg.name.text(src)).cloned();
            }
            let (ret, ptys) = structs.gen_delegate_sigs.get(&(seg.name.text(src).to_string(), all.len()))?;
            let args: Vec<IrType> = all.iter().map(|a| lower_value_ty(a, src, structs, env)).collect();
            let subst = |t: &IrType| match t {
                IrType::Int { bits, signed: false } if *bits >= 0xF000 => args[(*bits - 0xF000) as usize],
                other => *other,
            };
            Some((subst(ret), ptys.iter().map(subst).collect()))
        }
        _ => None,
    }
}

/// N4/DE-T2: for an `event T Name;` member, record the event under `(id, Name)`
/// and return its backing field type (`Multicast`). `None` for any other member
/// (or an event whose `T` is not a registered concrete delegate, or when the
/// corlib `Multicast` is absent — it then degrades to an ordinary field).
fn event_field_ty(m: &Member, id: StructId, src: &str, t: &mut StructTable, _env: TyEnv) -> Option<IrType> {
    let Member::Field {
        ty,
        name,
        is_event,
        ..
    } = m
    else {
        return None;
    };
    // N15: a field of type `Event<D>` is an event of delegate `D`.
    let dty = if *is_event { ty } else { event_inner_ty(ty, src)? };
    let sig = delegate_sig_of(dty, src, t, _env)?;
    let mid = *t.by_name.get("Multicast")?;
    t.events.insert((id, name.text(src).to_string()), sig);
    Some(IrType::Struct(mid))
}

/// N15: `D` of an `Event<D>` type (corlib has no `Event<T>` struct: it is the
/// same `Multicast` an `event` member is).
fn event_inner_ty<'a>(ty: &'a AstType, src: &str) -> Option<&'a AstType> {
    match ty {
        AstType::Path { segments, .. }
            if segments.len() == 1 && segments[0].name.text(src) == "Event" && segments[0].args.len() == 1 =>
        {
            Some(&segments[0].args[0])
        }
        _ => None,
    }
}

fn register_struct_names(items: &[Item], prefix: &str, src: &str, t: &mut StructTable) {
    for item in items {
        match item {
            Item::Namespace {
                body: Some(body), ..
            } => register_struct_names(body, prefix, src, t),
            Item::Type(td) => register_type_struct(td, prefix, src, t),
            _ => {}
        }
    }
}

fn register_type_struct(td: &TypeDecl, prefix: &str, src: &str, t: &mut StructTable) {
    let _sg = crate::scope::enter_decl(td);
    let new_prefix = format!("{prefix}{}.", td.name.text(src));
    // Register non-generic value `struct`s (inline), `class`es (referenced), and
    // `interface`s (pointer-like, no layout — itables.md §4/§5 T1); generics
    // await monomorphization, enums are separate. An interface gets an EMPTY
    // `StructDef` (no `$header`, no fields; it is never instantiated) — IT-T2
    // fills its method slots into `imethods`, not into `defs`/`methods`.
    if let Some(kind) = struct_kind(td)
        && td.generic_params.is_empty()
    {
        let name = crate::scope::reg_name(td, src);
        if !t.by_name.raw(&name).is_some() {
            let id = StructId(t.defs.len() as u32);
            t.defs.push(StructDef {
                name: name.clone(),
                fields: Vec::new(),
            });
            t.kinds.push(kind);
            t.prefixes.push(new_prefix.clone());
            t.ctors.push(Vec::new());
            t.dtors.push(None);
            t.methods.push(HashMap::new());
            t.field_elems.push(Vec::new());
            t.bases.push(None);
            t.virtuals.push(Vec::new());
            t.vslots.push(HashMap::new());
            t.vimpls.push(Vec::new());
            // itables (IT-T1): keep the per-id Vec fields in lockstep.
            t.iface_bases.push(Vec::new());
            t.imethods.push(Vec::new());
            t.idefaults.push(Vec::new());
            // RF-T3: compute this type's reflection strip policy from its
            // `[Reflect(flags)]` / `[AlwaysInclude]` attributes (the module
            // default for an un-annotated type). Recorded per-id and read when
            // populating `Module::type_meta`.
            t.policies
                .push(reflect_policy(&td.attributes, src, reflect_default()));
            // CA-T1: collect this type's RAW custom-attribute data in LOCKSTEP
            // with `policies` (inside the dedup guard, so a duplicate/prelude
            // simple-name — which gets no `defs`/`policies` entry — also gets no
            // `type_attr_data` entry, keeping all three vectors parallel). Raw
            // (simple-name + const-folded args); names are resolved → dense ids in
            // CA-T3. Behavior-preserving: collected here, unread until CA-T3.
            t.type_attr_data.push(collect_attr_data(&td.attributes, src));
            t.by_name.insert(name, id);
        }
    }
    let _sg = crate::scope::enter_decl(td);
    for m in &td.members {
        if let Member::Nested(n) = m {
            register_type_struct(n, &new_prefix, src, t);
        }
    }
}

/// N8: record every `function R(P)`-typed field's signature by field name
/// (see `StructTable::field_fn_sigs`).
fn register_field_fn_sigs(items: &[Item], src: &str, t: &mut StructTable) {
    fn walk_type(td: &TypeDecl, src: &str, t: &mut StructTable) {
        let _sg = crate::scope::enter_decl(td);
        let _sg = crate::scope::enter_decl(td);
        for m in &td.members {
            match m {
                Member::Field { name, ty: ty @ AstType::Function { is_delegate: false, .. }, .. } => {
                    let sig = ret_fn_sig_of_ty(ty, src, t, &[]);
                    let key = name.text(src).to_string();
                    match t.field_fn_sigs.get(&key) {
                        None => {
                            t.field_fn_sigs.insert(key, sig);
                        }
                        Some(prev) if *prev != sig => {
                            t.field_fn_sigs.insert(key, None);
                        }
                        _ => {}
                    }
                }
                Member::Nested(n) => walk_type(n, src, t),
                _ => {}
            }
            if let Member::Field { name, ty, .. } = m {
                let is_arr = matches!(ty, AstType::Array { .. });
                let key = format!("{}.{}", td.name.text(src), name.text(src));
                let e = t.array_fields.entry(key).or_insert(is_arr);
                *e &= is_arr;
            }
        }
    }
    for item in items {
        match item {
            Item::Namespace {
                body: Some(body), ..
            } => register_field_fn_sigs(body, src, t),
            Item::Type(td) => walk_type(td, src, t),
            _ => {}
        }
    }
}

/// N8: record, per member name, the int-backed enum its declared type names
/// (see `StructTable::member_enums`). A same-named member of another type
/// conflicts the entry to `None`.
/// N9: the int-backed enums named among `ty`'s generic arguments.
fn ty_arg_enums(ty: &AstType, src: &str, t: &StructTable) -> Vec<String> {
    let mut out = Vec::new();
    if let AstType::Path { segments, .. } = ty
        && let Some(seg) = segments.last()
    {
        for a in &seg.args {
            if let AstType::Path { segments: s2, .. } = a
                && let Some(l) = s2.last()
                && l.args.is_empty()
                && t.enums.contains_key(l.name.text(src))
                && !out.iter().any(|o: &String| o == l.name.text(src))
            {
                out.push(l.name.text(src).to_string());
            }
        }
    }
    out
}

fn register_member_enums(items: &[Item], src: &str, t: &mut StructTable) {
    fn ty_enum(ty: &AstType, src: &str, t: &StructTable) -> Option<String> {
        if let AstType::Path { segments, .. } = ty
            && let Some(seg) = segments.last()
            && seg.args.is_empty()
            && t.enums.contains_key(seg.name.text(src))
        {
            return Some(seg.name.text(src).to_string());
        }
        None
    }
    fn walk_type(td: &TypeDecl, src: &str, t: &mut StructTable) {
        let _sg = crate::scope::enter_decl(td);
        let _sg = crate::scope::enter_decl(td);
        for m in &td.members {
            let (name, ty) = match m {
                Member::Method { name, return_ty, .. } => (name, return_ty),
                Member::Field { name, ty, .. } | Member::Property { name, ty, .. } => (name, ty),
                Member::Nested(n) => {
                    walk_type(n, src, t);
                    continue;
                }
                _ => continue,
            };
            let en = ty_enum(ty, src, t);
            let bare = name.text(src).to_string();
            let qual = format!("{}.{bare}", td.name.text(src));
            let args = ty_arg_enums(ty, src, t);
            if !args.is_empty() {
                for key in [bare.clone(), qual.clone()] {
                    match t.member_arg_enums.get(&key) {
                        None => {
                            t.member_arg_enums.insert(key, Some(args.clone()));
                        }
                        Some(prev) if prev.as_ref() != Some(&args) => {
                            t.member_arg_enums.insert(key, None);
                        }
                        _ => {}
                    }
                }
            }
            for key in [bare, qual] {
                match t.member_enums.get(&key) {
                    None => {
                        t.member_enums.insert(key, en.clone());
                    }
                    Some(prev) if *prev != en => {
                        t.member_enums.insert(key, None);
                    }
                    _ => {}
                }
            }
        }
    }
    for item in items {
        match item {
            Item::Namespace {
                body: Some(body), ..
            } => register_member_enums(body, src, t),
            Item::Type(td) => walk_type(td, src, t),
            _ => {}
        }
    }
}

/// Record every int-backed `enum` and the integer value of each of its cases.
/// Cases number sequentially from `0`; an explicit `= N` (integer literal) sets
/// the running counter, so the next unannotated case is `N + 1`. A case whose
/// `value` is a non-integer-literal expression (can't be evaluated here) falls
/// back to the sequential counter rather than failing. Recurses into namespaces
/// and nested types so enums declared anywhere are registered.
fn register_enums(items: &[Item], src: &str, t: &mut StructTable) {
    for item in items {
        match item {
            Item::Namespace {
                body: Some(body), ..
            } => register_enums(body, src, t),
            Item::Type(td) => register_enum_type(td, src, t),
            _ => {}
        }
    }
}

/// Whether any case of an `enum` carries a payload (`Some(int32)`), making it a
/// tagged union rather than a plain int-backed enum.
fn enum_has_payload(td: &TypeDecl) -> bool {
    let _sg = crate::scope::enter_decl(td);
    td.members
        .iter()
        .any(|m| matches!(m, Member::EnumCase { payload, .. } if !payload.is_empty()))
}

/// Extract `(case name, binding-name spans)` from a `match`/`case` pattern:
/// `.Some(let v)` / `Enum.Some(let v)` → `("Some", [v])`; `.None` / `Enum.None`
/// → `("None", [])`. `None` if the pattern isn't an enum-case shape. (The parser
/// keeps the bound name's span in a `let v` binding, so `args` are `Ident`s.)
fn enum_pattern(pat: &Expr, src: &str) -> Option<(String, Vec<Span>)> {
    match pat {
        Expr::Call { callee, args, .. } => {
            let case = match &**callee {
                Expr::DotIdent { name, .. } | Expr::Member { name, .. } => {
                    name.text(src).to_string()
                }
                _ => return None,
            };
            let binds = args
                .iter()
                .filter_map(|a| match a {
                    Expr::Ident(s) => Some(*s),
                    _ => None,
                })
                .collect();
            Some((case, binds))
        }
        Expr::DotIdent { name, .. } | Expr::Member { name, .. } => {
            Some((name.text(src).to_string(), Vec::new()))
        }
        _ => None,
    }
}

/// Whether `e` is the `default` value expression — bare `default` (which parses
/// to `Expr::Ident("default")`, since `default` is a prefix keyword treated as a
/// primary) or `default(T)` (an `Expr::Call` on that ident). Used to give a
/// target-typed `default` a proper zero (MX-T4.5 `.Err → default`) instead of
/// the unresolved-ident `undef`.
fn is_default_expr(e: &Expr, src: &str) -> bool {
    match e {
        Expr::Ident(s) => s.text(src) == "default",
        Expr::Call { callee, .. } => {
            matches!(&**callee, Expr::Ident(s) if s.text(src) == "default")
        }
        _ => false,
    }
}

fn register_enum_type(td: &TypeDecl, src: &str, t: &mut StructTable) {
    let _sg = crate::scope::enter_decl(td);
    // Record EVERY enum's case→value table (the int-backed view). A payload-bearing
    // enum may *also* be reclassified as a tagged-union struct by
    // `register_payload_enums` (which takes precedence in type resolution and
    // construction); this int-backed entry is the fallback for enums whose payload
    // we can't yet lay out — e.g. heterogeneous cases like `A(int), B(float)`.
    if td.kind == TypeKind::Enum {
        let enum_name = crate::scope::reg_name(td, src);
        let mut next: i64 = 0;
        let _sg = crate::scope::enter_decl(td);
        for m in &td.members {
            if let Member::EnumCase { name, value, .. } = m {
                // An explicit `= <int literal>` sets the value and reseeds the
                // counter; anything else (or no value) takes the sequential one.
                // `wrapping_add` so a case pinned at `i64::MAX` (real-beef
                // flag/sentinel enums do this) doesn't overflow the counter.
                // N12: `(.)'A'` / `'A'` — a char code.
                let value = match value {
                    Some(Expr::Cast { operand, .. }) => Some(&**operand),
                    v => v.as_ref(),
                };
                let val = match value {
                    Some(Expr::Int(s)) => {
                        let v = parse_int(s.text(src)) as i64;
                        next = v.wrapping_add(1);
                        v
                    }
                    Some(Expr::Char(s)) => {
                        let v = decode_char_literal(s.text(src)) as i64;
                        next = v.wrapping_add(1);
                        v
                    }
                    // N14: `-2`, `1 << 3`, `A | B`: a constant expression
                    // over literals and the cases declared before it.
                    Some(e) if let Some(v) = enum_case_const(e, src, t.enums.get(&enum_name)) => {
                        next = v.wrapping_add(1);
                        v
                    }
                    _ => {
                        let v = next;
                        next = next.wrapping_add(1);
                        v
                    }
                };
                t.enums
                    .entry(enum_name.clone())
                    .or_default()
                    .insert(name.text(src).to_string(), val);
            }
        }
    }
    // Enums can be declared as nested types too.
    let _sg = crate::scope::enter_decl(td);
    for m in &td.members {
        if let Member::Nested(n) = m {
            register_enum_type(n, src, t);
        }
    }
}

/// Register payload-bearing `enum`s as tagged-union value structs. Each becomes a
/// struct `{$disc:i32, $p0, $p1, …}`: field 0 is the discriminant, and the payload
/// slots are sized to the widest case (slot `i`'s type comes from the first case
/// with an `i`-th field — a homogeneous-position union; heterogeneous payload
/// types per slot are a follow-on). Runs *after* `fill_struct_fields` so that pass
/// can't overwrite the synthetic field list. Records `payload_enums` (name → id)
/// for type resolution + construction, and `enum_cases` (id → cases) for both.
fn register_payload_enums(items: &[Item], src: &str, t: &mut StructTable) {
    for item in items {
        match item {
            Item::Namespace {
                body: Some(body), ..
            } => register_payload_enums(body, src, t),
            Item::Type(td) => register_payload_enum_type(td, src, t),
            _ => {}
        }
    }
}

/// Whether a payload enum can be laid out as a tagged-union struct that also
/// carries methods: no base/interface, and every member is a case, a method, or
/// a computed (body-having) property (so we can register and emit those members,
/// e.g. `Option`'s `GetValueOrDefault`, MX-T4.5 `Result<T,E>`'s `Unwrap`). A
/// base-bearing enum (corlib `Result<T> : IDisposable`) stays int-backed, exactly
/// as before. Gates both the non-generic layout (`register_payload_enum_type`)
/// and the generic monomorphization path (`index_generic_decls` /
/// `register_payload_enum_mono`).
fn enum_is_layoutable(td: &TypeDecl) -> bool {
    let _sg = crate::scope::enter_decl(td);
    td.bases.is_empty()
        && td.members.iter().all(|m| match m {
            Member::EnumCase { .. } | Member::Method { .. } => true,
            // Computed (body-having) properties only: an *auto* property needs a
            // synthesized backing field, but the enum's layout is fixed
            // (`$disc, $p0…`) and the `fill_layout = false` member fill won't add
            // one — so an auto-property-bearing enum stays int-backed.
            Member::Property { accessors, .. } => accessors
                .iter()
                .all(|a| !matches!(a.body, MethodBody::None)),
            _ => false,
        })
}

/// Static byte size of a scalar / pointer / reference IR type, for sizing a
/// heterogeneous payload-enum union slot. `None` for aggregates (`struct`) and
/// `void`, whose size needs the target DataLayout.
fn scalar_size(t: IrType) -> Option<u32> {
    match t {
        IrType::Bool => Some(1),
        IrType::Int { bits, .. } => Some(u32::from(bits) / 8),
        IrType::Float { bits } => Some(u32::from(bits) / 8),
        IrType::Ptr | IrType::Ref(_) => Some(8),
        IrType::Struct(_) | IrType::Void => None,
    }
}

/// The union slot types for a payload enum's cases: max arity across cases, each
/// slot the agreed type (homogeneous position) or the widest scalar member (a
/// heterogeneous position — each case stores/loads its own type, the slot just
/// reserves bytes). `None` if a heterogeneous position holds a `struct` payload,
/// which can't be sized without the target DataLayout (such enums stay int-backed).
fn payload_enum_slots(cases: &[(String, i64, Vec<IrType>)]) -> Option<Vec<IrType>> {
    let maxf = cases.iter().map(|(_, _, p)| p.len()).max().unwrap_or(0);
    let mut slots = Vec::with_capacity(maxf);
    for i in 0..maxf {
        let tys: Vec<IrType> = cases
            .iter()
            .filter_map(|(_, _, p)| p.get(i).copied())
            .collect();
        let Some(&first) = tys.first() else {
            slots.push(IrType::I64);
            continue;
        };
        if tys.iter().all(|&t| t == first) {
            slots.push(first);
        } else if tys.iter().all(|&t| scalar_size(t).is_some()) {
            slots.push(
                tys.iter()
                    .copied()
                    .max_by_key(|&t| scalar_size(t).unwrap())
                    .unwrap(),
            );
        } else {
            return None;
        }
    }
    Some(slots)
}

fn register_payload_enum_type(td: &TypeDecl, src: &str, t: &mut StructTable) {
    let _sg = crate::scope::enter_decl(td);
    if td.kind == TypeKind::Enum
        && enum_has_payload(td)
        && enum_is_layoutable(td)
        && td.generic_params.is_empty()
        && !t.by_name.raw(&crate::scope::reg_name(td, src)).is_some()
    {
        let enum_name = crate::scope::reg_name(td, src);
        // Collect cases as (name, discriminant, payload field IR types). Discriminants
        // number sequentially from 0; an explicit `= <int>` reseeds the counter
        // (mirroring the int-backed path).
        let mut cases: Vec<(String, i64, Vec<IrType>)> = Vec::new();
        let mut decl_tys: Vec<(i64, Vec<String>)> = Vec::new();
        let mut next: i64 = 0;
        let _sg = crate::scope::enter_decl(td);
        for m in &td.members {
            if let Member::EnumCase {
                name,
                value,
                payload,
                ..
            } = m
            {
                let disc = match value {
                    Some(Expr::Int(s)) => {
                        let v = parse_int(s.text(src)) as i64;
                        next = v.wrapping_add(1);
                        v
                    }
                    _ => {
                        let v = next;
                        next = next.wrapping_add(1);
                        v
                    }
                };
                let ptys: Vec<IrType> = payload
                    .iter()
                    .map(|p| lower_ty_env(&p.ty, src, t, &[]))
                    .collect();
                cases.push((name.text(src).to_string(), disc, ptys));
                decl_tys.push((disc, payload.iter().map(|p| p.ty.span().text(src).to_string()).collect()));
            }
        }
        // Payload slot layout (`payload_enum_slots`): each position is the agreed
        // type, or the widest scalar for a heterogeneous one. `None` ⇒ a
        // heterogeneous *struct* payload we can't size — keep the enum int-backed.
        if let Some(slots) = payload_enum_slots(&cases) {
            let mut fields = vec![FieldDef {
                name: "$disc".to_string(),
                ty: IrType::Int {
                    bits: 32,
                    signed: true,
                },
            }];
            for (i, slot_ty) in slots.iter().enumerate() {
                fields.push(FieldDef {
                    name: format!("$p{i}"),
                    ty: *slot_ty,
                });
            }
            let nfields = fields.len();
            let id = StructId(t.defs.len() as u32);
            t.defs.push(StructDef {
                name: enum_name.clone(),
                fields,
            });
            t.kinds.push(StructKind::Value);
            t.prefixes.push(format!("{enum_name}."));
            t.ctors.push(Vec::new());
            t.dtors.push(None);
            t.methods.push(HashMap::new());
            t.field_elems.push(vec![None; nfields]);
            t.bases.push(None);
            t.virtuals.push(Vec::new());
            t.vslots.push(HashMap::new());
            t.vimpls.push(Vec::new());
            // itables (IT-T1): keep the per-id Vec fields in lockstep.
            t.iface_bases.push(Vec::new());
            t.imethods.push(Vec::new());
            t.idefaults.push(Vec::new());
            // RF-T3: a payload (tagged-union) enum struct gets the always-on
            // minimum policy (its `[Reflect]` attributes are not yet plumbed).
            t.policies.push(ReflectPolicy::TYPE);
            // CA-T1: lockstep with `policies` — a payload enum's attributes are
            // not yet plumbed, so push an EMPTY raw-attr list.
            t.type_attr_data.push(Vec::new());
            t.by_name.insert(enum_name.clone(), id);
            t.payload_enums.insert(enum_name, id);
            t.enum_cases.insert(id, cases);
            for (d, tys) in decl_tys {
                t.case_payload_tys.insert((id, d), tys);
            }
        }
    }
    let _sg = crate::scope::enter_decl(td);
    for m in &td.members {
        if let Member::Nested(n) = m {
            register_payload_enum_type(n, src, t);
        }
    }
}

/// Register a *generic* payload enum's monomorph (`Option<int>`) as a tagged-union
/// struct, reusing the mono's already-allocated `id`. Runs after the member-fill
/// pass (which leaves an enum mono with empty fields), so it OVERWRITES that id's
/// layout. Payload types resolve through the mono's `env` (so `T` → concrete), and
/// the mangled name (`Option$i32`) maps to `id` for type resolution + construction.
fn register_payload_enum_mono(
    id: StructId,
    td: &TypeDecl,
    src: &str,
    env: TyEnv,
    t: &mut StructTable,
) {
    let _sg = crate::scope::enter_decl(td);
    // `enum_is_layoutable` (not `enum_is_simple`) so a method/property-bearing
    // generic payload enum (MX-T4.5 `Result<T,E>` with `Unwrap`) still gets its
    // `{$disc, $p0…}` tagged-union layout + `enum_cases` + `payload_enums` entry
    // at the mono id — matching the non-generic layoutable path (register_payload_
    // enum_type). Methods are emitted by the generic-type mono machinery.
    if !(enum_has_payload(td) && enum_is_layoutable(td)) {
        return;
    }
    // Collect cases (payload types resolved through the mono env).
    let mut cases: Vec<(String, i64, Vec<IrType>)> = Vec::new();
    let mut next: i64 = 0;
    let _sg = crate::scope::enter_decl(td);
    for m in &td.members {
        if let Member::EnumCase {
            name,
            value,
            payload,
            ..
        } = m
        {
            let disc = match value {
                Some(Expr::Int(s)) => {
                    let v = parse_int(s.text(src)) as i64;
                    next = v.wrapping_add(1);
                    v
                }
                _ => {
                    let v = next;
                    next = next.wrapping_add(1);
                    v
                }
            };
            let ptys: Vec<IrType> = payload
                .iter()
                .map(|p| lower_ty_env(&p.ty, src, t, env))
                .collect();
            cases.push((name.text(src).to_string(), disc, ptys));
        }
    }
    // Union slot layout — each position the agreed type or the widest scalar (see
    // `payload_enum_slots`); `None` ⇒ a heterogeneous struct payload (kept int-backed).
    let Some(slots) = payload_enum_slots(&cases) else {
        return;
    };
    let mut fields = vec![FieldDef {
        name: "$disc".to_string(),
        ty: IrType::Int {
            bits: 32,
            signed: true,
        },
    }];
    for (i, slot_ty) in slots.iter().enumerate() {
        fields.push(FieldDef {
            name: format!("$p{i}"),
            ty: *slot_ty,
        });
    }
    let nfields = fields.len();
    // Overwrite the mono struct's (empty) layout in place.
    t.defs[id.0 as usize].fields = fields;
    t.field_elems[id.0 as usize] = vec![None; nfields];
    let argtys: Vec<IrType> = env.iter().map(|(_, ty)| *ty).collect();
    let mangled = mangle_generic(td.name.text(src), &argtys);
    t.payload_enums.insert(mangled, id);
    t.enum_cases.insert(id, cases);
}

fn fill_struct_fields(items: &[Item], src: &str, t: &mut StructTable) {
    for item in items {
        match item {
            Item::Namespace {
                body: Some(body), ..
            } => fill_struct_fields(body, src, t),
            Item::Type(td) => fill_type_struct(td, src, t),
            _ => {}
        }
    }
}

/// Fill `id`'s field layout (and per-field pointer-element types) from `td`'s
/// instance fields, resolving any generic type-parameters through `env`. Shared
/// by ordinary types (`env = &[]`) and monomorphized generic instantiations
/// (where `td` is the generic declaration and `env` maps its params to concrete
/// types). A class carries a `$header` (ClassVData*) at offset 0; a value struct
/// has none.
fn fill_fields_at(
    td: &TypeDecl,
    id: StructId,
    kind: StructKind,
    env: TyEnv,
    src: &str,
    t: &mut StructTable,
) {
    let _sg = crate::scope::enter_decl(td);
    let mut fields = Vec::new();
    let mut elems: Vec<Option<IrType>> = Vec::new();
    if matches!(kind, StructKind::Ref) {
        fields.push(FieldDef {
            name: "$header".into(),
            ty: IrType::Ptr,
        });
        elems.push(None);
    }
    // N11: `struct X : int32` — a value struct over a primitive: its value is
    // a leading `$value` field of that type.
    if matches!(kind, StructKind::Value)
        && let Some(AstType::Path { segments, .. }) = td.bases.first()
        && segments.len() == 1
        && segments[0].args.is_empty()
        && let p @ (IrType::Int { .. } | IrType::Float { .. } | IrType::Bool) = primitive(segments[0].name.text(src))
    {
        fields.push(FieldDef { name: "$value".into(), ty: p });
        elems.push(None);
        t.prim_backed.insert(id, p);
    }
    let _sg = crate::scope::enter_decl(td);
    for m in &td.members {
        if let Member::Field {
            ty,
            name,
            modifiers,
            init,
            ..
        } = m
        {
            // Instance fields only — statics/consts aren't in the layout.
            if modifiers
                .iter()
                .any(|(mo, _)| matches!(mo, Modifier::Static | Modifier::Const))
            {
                // A `static` field becomes a mutable module global keyed by its
                // `{prefix}{field}` symbol (e.g. "Counter.Total"). Register it
                // here, then fall through to skip the instance layout. (Pure
                // non-static `Const` is unchanged: registered nowhere.)
                //
                // Only *scalar* statics (int/float/bool/ptr/ref) are registered:
                // an aggregate (`struct`) static can't be zero-initialized as a
                // single global cleanly, and — because the backend skips emitting
                // such a global — a member access through it (`Type.Field.x`)
                // would address a missing global and drop the receiver argument,
                // breaking call arity. Skipping aggregate statics keeps sema and
                // the backend in lock-step (every registered static has a real
                // global) and leaves the prior (unsupported) behavior intact.
                if modifiers
                    .iter()
                    .any(|(mo, _)| matches!(mo, Modifier::Static | Modifier::Const))
                {
                    let fty = lower_ty_env(ty, src, t, env);
                    if matches!(
                        fty,
                        IrType::Bool
                            | IrType::Int { .. }
                            | IrType::Float { .. }
                            | IrType::Ptr
                            | IrType::Ref(_)
                    ) {
                        let sym = format!("{}{}", t.prefixes[id.0 as usize], name.text(src));
                        // N4: a constant initializer becomes the global's.
                        if let Some(e) = init
                            && let Some(c) = const_field_init(e, fty, src)
                        {
                            t.static_inits.insert(sym.clone(), c);
                        }
                        if let Some(el) = pointer_elem_env(ty, src, t, env) {
                            t.static_elems.insert(sym.clone(), el);
                        }
                        if matches!(ty, AstType::Array { .. }) {
                            t.static_arrays.insert(sym.clone());
                        }
                        t.statics.insert(sym, fty);
                    }
                }
                continue;
            }
            let fty = match event_field_ty(m, id, src, t, env) {
                Some(ev) => ev,
                None => lower_ty_env(ty, src, t, env),
            };
            elems.push(pointer_elem_env(ty, src, t, env));
            fields.push(FieldDef {
                name: name.text(src).to_string(),
                ty: fty,
            });
            // A constant field default (`int32 v = 9;`) is recorded by name so it
            // can be applied at construction (after inheritance reindexes fields).
            if let Some(e) = init
                && let Some(c) = const_field_init(e, fty, src)
            {
                t.field_inits
                    .entry(id)
                    .or_default()
                    .push((name.text(src).to_string(), c));
            }
            // N8: any other initializer runs in the type's `$finit`.
            else if let Some(e) = init
                && !is_default_expr(e, src)
                && !matches!(e, Expr::Ident(q) if q.text(src) == "?")
            {
                t.field_init_dyn
                    .entry(id)
                    .or_default()
                    .push(name.text(src).to_string());
            }
        }
    }
    // N12: an initializer block `this { … }` runs in the type's `$finit`.
    if td.kind != TypeKind::Extension
        && td.members.iter().any(|m| matches!(m, Member::Constructor { span, .. } if is_init_block(*span, src)))
    {
        t.field_init_dyn.entry(id).or_default();
    }
    // An instance auto-property (at least one body-less accessor) gets a
    // compiler-synthesized backing field `{Name}$prop`; the `$` keeps it out
    // of the user namespace. An all-computed property (every accessor has a
    // body) needs no storage and is skipped. Statics aren't in the layout.
    let _sg = crate::scope::enter_decl(td);
    for m in &td.members {
        if let Member::Property {
            ty,
            name,
            accessors,
            modifiers,
            ..
        } = m
        {
            if modifiers
                .iter()
                .any(|(mo, _)| matches!(mo, Modifier::Static))
            {
                continue;
            }
            if !accessors.iter().any(|a| matches!(a.body, MethodBody::None)) {
                continue;
            }
            let pty = lower_ty_env(ty, src, t, env);
            elems.push(pointer_elem_env(ty, src, t, env));
            fields.push(FieldDef {
                name: format!("{}$prop", name.text(src)),
                ty: pty,
            });
        }
    }
    t.defs[id.0 as usize].fields = fields;
    t.field_elems[id.0 as usize] = elems;
}

/// Register `id`'s layout, constructors, destructor, and method table from
/// `td`'s members, resolving generic type-parameters through `env`. Shared by
/// ordinary types (`env = &[]`, `id` from the name table) and monomorphized
/// instantiations (`td` is the generic decl, `id`/prefix the monomorph's,
/// `env` its parameter substitutions). `t.prefixes[id]` supplies the mangled
/// symbol prefix in both cases.
/// Register `td`'s constructors, destructor, and method signatures at `id`. When
/// `fill_layout` is set (the usual case) it first lays out `id`'s fields and
/// records its base; a reclassified payload enum passes `false`, since its
/// tagged-union layout was already built by `register_payload_enums` and an
/// (instance-field-less) refill would clobber it.
fn fill_members_at(
    td: &TypeDecl,
    id: StructId,
    kind: StructKind,
    env: TyEnv,
    src: &str,
    t: &mut StructTable,
    fill_layout: bool,
) {
    let _sg = crate::scope::enter_decl(td);
    if fill_layout {
        fill_fields_at(td, id, kind, env, src, t);

        // Single inheritance: record the first base that resolves to a *class*.
        // `apply_inheritance` later composes its fields/methods into this type.
        // BASE-ROUTING GUARD (itables.md §5 T1 / R6): an interface is now a
        // registered type, so `lower_ty_env` resolves an interface base to
        // `Ref(iface_id)`. Without the `matches!(kinds[bid], Ref)` guard, a
        // class listing an interface base (`class X : IFace, Base`) would record
        // the INTERFACE as its single inheritance base — corrupting
        // `apply_inheritance`. Only a class-kind base may be the inheritance
        // base here; interface-kind bases are routed into `iface_bases` by
        // IT-T2's `collect_iface_bases`. This guard ships atomically with the
        // type-flip so registration is safe.
        if matches!(kind, StructKind::Ref) {
            for b in &td.bases {
                if let IrType::Ref(bid) = lower_ty_env(b, src, t, env)
                    && bid != id
                    && matches!(t.kinds[bid.0 as usize], StructKind::Ref)
                {
                    t.bases[id.0 as usize] = Some(bid);
                    break;
                }
            }
        }
    }

    // Constructors (one per distinct arity → `$ctorN`), a destructor, and the
    // this-aware method table for call resolution. The implicit `this` is a
    // reference to the instance body.
    let _sg = crate::scope::enter_decl(td);
    for m in &td.members {
        match m {
            Member::Constructor { span, .. } if is_init_block(*span, src) => {}
            Member::Constructor { params, span, .. } => {
                let arity = params.len();
                let mut ps = vec![IrType::Ref(id)];
                for p in params {
                    ps.push(lower_ty_env(&p.ty, src, t, env));
                }
                // N9: overloaded by parameter types too. The first ctor of an
                // arity is `$ctor{N}`; the k-th more of that arity `$ctor{N}_{k}`.
                let key = (id, span.file.0, span.lo);
                if !t.ctor_decls.contains_key(&key) {
                    let k = t.ctors[id.0 as usize]
                        .iter()
                        .filter(|c| c.params.len() == arity + 1)
                        .count();
                    let full_name = if k == 0 {
                        format!("{}$ctor{arity}", t.prefixes[id.0 as usize])
                    } else {
                        format!("{}$ctor{arity}_{k}", t.prefixes[id.0 as usize])
                    };
                    t.ctor_decls.insert(key, full_name.clone());
                    t.ctors[id.0 as usize].push(MethodSig {
                        full_name,
                        ret: IrType::Void,
                        params: ps,
                        is_instance: true,
                        variadic: None,
                        param_fn_sigs: Vec::new(),
                        defaults: param_default_texts(params, src),
                    });
                }
            }
            Member::Destructor { .. } => {
                t.dtors[id.0 as usize] = Some(format!("{}$dtor", t.prefixes[id.0 as usize]));
            }
            // N12: a field destructor gives the type a `$dtor` (synthesized
            // when it declares no `~this()`).
            Member::Field { dtor: Some(_), modifiers, .. }
                if !modifiers.iter().any(|(mo, _)| matches!(mo, Modifier::Static | Modifier::Const)) =>
            {
                t.dtors[id.0 as usize] = Some(format!("{}$dtor", t.prefixes[id.0 as usize]));
            }
            Member::Method {
                return_ty,
                name,
                params,
                body,
                modifiers,
                attributes,
                generic_params,
                explicit_iface,
                ..
            } => {
                // A generic method is emitted only as monomorphs (its `T` is
                // unresolved here); skip it in the ordinary method table.
                if !generic_params.is_empty() {
                    continue;
                }
                let nm = name.text(src).to_string();
                let explicit: Vec<IrType> = params
                    .iter()
                    .map(|p| param_ir_ty(p, src, t, env))
                    .collect();
                // FV-T6b: parallel inner `(ret, ptys)` for any `function R(P)`
                // param, so an inline-lambda arg at this method can be
                // target-typed from the resolved sig (kept only if some param is
                // a function type — otherwise an empty vec, no cost).
                let fn_param_sigs: Vec<Option<(IrType, Vec<IrType>)>> =
                    params.iter().map(|p| param_fn_sig(p, src, t, env)).collect();
                let fn_param_sigs = if fn_param_sigs.iter().any(|s| s.is_some()) {
                    fn_param_sigs
                } else {
                    Vec::new()
                };
                // An `abstract` instance method is body-less but reserves a
                // vtable slot a derived `override` fills; it mangles like a real
                // method (below) so the base vtable entry references a symbol
                // that's never defined → emitted as a null slot.
                let is_abstract = matches!(body, MethodBody::None)
                    && modifiers
                        .iter()
                        .any(|(mo, _)| matches!(mo, Modifier::Abstract));
                // A body-having (or `abstract`) method emits `{prefix}{name}` —
                // suffixed by parameter types when it's a *later* overload of
                // that name (the first keeps the plain symbol). A body-less
                // `[Intrinsic]`/`[LinkName]` extern resolves to its symbol; any
                // other body-less member (interface signature) isn't callable
                // and is skipped.
                let full_name = if matches!(body, MethodBody::None) && !is_abstract {
                    match extern_symbol(attributes, src) {
                        Some(sym) => sym,
                        None => continue,
                    }
                } else {
                    let base = format!("{}{}", t.prefixes[id.0 as usize], nm);
                    if t.methods[id.0 as usize]
                        .get(&nm)
                        .is_some_and(|b| !b.is_empty())
                    {
                        format!("{base}${}", type_codes(&explicit))
                    } else {
                        base
                    }
                };
                let is_instance = !modifiers
                    .iter()
                    .any(|(mo, _)| matches!(mo, Modifier::Static));
                t.param_enum_tys.insert(
                    full_name.clone(),
                    params.iter().map(|p| p.ty.span().text(src).to_string()).collect(),
                );
                let mut ps = Vec::new();
                if is_instance {
                    ps.push(IrType::Ref(id));
                }
                ps.extend(explicit.iter().copied());
                // A trailing `params T[]` makes the method variadic: record the
                // element type `T` so a call can pack its overflow args into a `T[]`.
                let variadic = params
                    .last()
                    .filter(|p| matches!(p.modifier, Some((ParamModifier::Params, _))))
                    .and_then(|p| pointer_elem_env(&p.ty, src, t, env));
                let sig = MethodSig {
                    full_name,
                    // FV-T3: a `function R(P)` return type lowers to `$Func`
                    // (closure-carrying position), so a call-site that consumes
                    // the result sees the value-struct, not a bare `Ptr`.
                    ret: lower_value_ty(return_ty, src, t, env),
                    params: ps,
                    is_instance,
                    variadic,
                    param_fn_sigs: fn_param_sigs,
                    defaults: param_default_texts(params, src),
                };
                // N11: a static method whose first parameter is `this T` is
                // also callable as `recv.M(…)` on a `T` receiver.
                if !is_instance
                    && let Some(p0) = params.first()
                    && let Some((m @ (ParamModifier::This | ParamModifier::ThisRef), _)) = p0.modifier
                {
                    let recv_ty = lower_value_ty(&p0.ty, src, t, env);
                    let list = t.ext_methods.entry(nm.clone()).or_default();
                    if !list.iter().any(|(s, _, _)| s.full_name == sig.full_name) {
                        list.push((sig.clone(), recv_ty, m == ParamModifier::ThisRef));
                    }
                }
                // A `virtual`/`override`/`abstract` instance method occupies a
                // vtable slot; record it (in declaration order) for layout. A
                // body-having one supplies the impl; an `abstract` one reserves
                // the slot with a null impl for a derived `override` to fill.
                let is_virtual = modifiers.iter().any(|(mo, _)| {
                    matches!(
                        mo,
                        Modifier::Virtual | Modifier::Override | Modifier::Abstract
                    )
                });
                if is_virtual && is_instance && (is_abstract || !matches!(body, MethodBody::None)) {
                    t.virtuals[id.0 as usize].push((nm.clone(), sig.full_name.clone()));
                }
                // IT-T2: an explicit interface implementation
                // (`Ret IFace.Member(…)`) registers under its bare name in
                // `methods[id]` as usual, but is ALSO recorded in `explicit_impls`
                // keyed by `(class, iface, name)` so `apply_itables` (IT-T3) can
                // disambiguate the itable slot when the class has a same-named
                // regular method. Only an interface-resolving qualifier is kept.
                if let Some(iface_ty) = explicit_iface
                    && let IrType::Ref(iface_id) = lower_ty_env(iface_ty, src, t, env)
                    && is_interface(t, iface_id)
                {
                    // N3: when the class ALSO declares a regular (non-explicit)
                    // method of the same name with the same formals (corlib
                    // `List<T>`: by-value `GetEnumerator()` beside the explicit
                    // `IEnumerable<T>.GetEnumerator()`), the explicit impl gets
                    // its own symbol and stays OUT of `methods[id]` — it is
                    // reachable only through the itable, and a direct call
                    // `xs.GetEnumerator()` keeps resolving to the regular one.
                    // `lower_type_at` emits it under the same symbol (it reads
                    // `explicit_impls`). Declaration order does not matter.
                    let shadowed = td.members.iter().any(|m2| {
                        matches!(m2, Member::Method { name: n2, params: p2, explicit_iface: None, generic_params: g2, .. }
                            if n2.text(src) == nm
                                && g2.is_empty()
                                && p2.iter().map(|p| param_ir_ty(p, src, t, env)).collect::<Vec<_>>() == explicit)
                    });
                    if shadowed {
                        let mut esig = sig.clone();
                        esig.full_name = format!(
                            "{}{}$explicit${}",
                            t.prefixes[id.0 as usize], nm, t.defs[iface_id.0 as usize].name
                        );
                        t.explicit_impls.insert((id, iface_id, nm.clone()), esig);
                        continue;
                    }
                    t.explicit_impls
                        .insert((id, iface_id, nm.clone()), sig.clone());
                }
                let bucket = t.methods[id.0 as usize].entry(nm).or_default();
                if !bucket.iter().any(|s| s.params == sig.params) {
                    bucket.push(sig);
                }
            }
            Member::Property {
                ty,
                name,
                accessors,
                modifiers,
                index_params,
                ..
            } => {
                // A `get` accessor registers as a `get_{Name}` instance method;
                // reading `obj.Name` calls it. Both computed (body-having) and
                // auto (body-less, backed by the synthesized `{Name}$prop`
                // field) accessors register here — lowering picks the body.
                // An indexer (`this[i]`) registers as `get_this`/`set_this` with
                // its bracket params threaded between `this` and `value`.
                let nm = name.text(src).to_string();
                let is_instance = !modifiers
                    .iter()
                    .any(|(mo, _)| matches!(mo, Modifier::Static));
                let pty = lower_ty_env(ty, src, t, env);
                let idx_tys: Vec<IrType> = index_params
                    .iter()
                    .map(|p| lower_ty_env(&p.ty, src, t, env))
                    .collect();
                for acc in accessors {
                    if matches!(acc.kind, AccessorKind::Get) {
                        let mut ps = Vec::new();
                        if is_instance {
                            ps.push(IrType::Ref(id));
                        }
                        ps.extend(idx_tys.iter().copied());
                        let sig = MethodSig {
                            full_name: format!("{}get_{}", t.prefixes[id.0 as usize], nm),
                            ret: pty,
                            params: ps,
                            is_instance,
                            variadic: None,
                            param_fn_sigs: Vec::new(),
                            defaults: Vec::new(),
                        };
                        let bucket = t.methods[id.0 as usize]
                            .entry(format!("get_{nm}"))
                            .or_default();
                        if !bucket.iter().any(|s| s.params == sig.params) {
                            bucket.push(sig);
                        }
                    }
                    // A `set` accessor registers as a `set_{Name}` instance
                    // method returning void, taking the property type as its
                    // (implicit `value`) parameter. Computed and auto alike.
                    if matches!(acc.kind, AccessorKind::Set) {
                        let mut ps = Vec::new();
                        if is_instance {
                            ps.push(IrType::Ref(id));
                        }
                        ps.extend(idx_tys.iter().copied());
                        ps.push(pty);
                        let sig = MethodSig {
                            full_name: format!("{}set_{}", t.prefixes[id.0 as usize], nm),
                            ret: IrType::Void,
                            params: ps,
                            is_instance,
                            variadic: None,
                            param_fn_sigs: Vec::new(),
                            defaults: Vec::new(),
                        };
                        let bucket = t.methods[id.0 as usize]
                            .entry(format!("set_{nm}"))
                            .or_default();
                        if !bucket.iter().any(|s| s.params == sig.params) {
                            bucket.push(sig);
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

/// CB-T0 — Merge a non-generic `extension Foo { … }` into the already-registered
/// type `id` (the reopened `class`/`struct Foo`), APPENDING members rather than
/// rebuilding the type. Distinct from [`fill_members_at`]'s full-type fill, which
/// OWNS the type's field list (`t.defs[id].fields = …`, clobbering it) and records
/// the inheritance base. Here:
///
/// * **Fields ADD, never replace.** Each extension instance field (and any
///   auto-property backing field) is *appended* after the base type's existing
///   fields/`$header`; the original field list and its per-field pointer-element
///   types are untouched. A `$header` is **not** re-added — the base class already
///   carries one at offset 0.
/// * **Field defaults survive.** New defaults are pushed onto the *existing*
///   `field_inits[id]` Vec (via `entry(id).or_default().push`), so the base type's
///   recorded defaults are preserved and the extension's are added.
/// * **Ctors/methods/virtuals/properties APPEND** through `fill_members_at` with
///   `fill_layout = false` (the same path the payload-enum reclassification uses
///   to avoid re-laying-out fields). Its existing per-signature dedup guards
///   (`ctors` arity check, `methods` `params`-equality check) mean a duplicate
///   member signature is **not** double-added; a legitimate `override`/`new` (a
///   distinct symbol/slot) still composes normally.
fn fill_extension_at(td: &TypeDecl, id: StructId, kind: StructKind, src: &str, t: &mut StructTable) {
    let _sg = crate::scope::enter_decl(td);
    append_extension_fields(td, id, kind, src, t);
    // Append ctors / methods / virtuals / property accessors. `fill_layout =
    // false` skips `fill_fields_at` (we just appended the layout) and the
    // base-recording (the base type already set `t.bases[id]`).
    fill_members_at(td, id, kind, &[], src, t, false);
}

/// Append `td`'s instance fields (and auto-property backing fields) onto the
/// existing layout at `id`, preserving everything already there. Mirrors the
/// field/static/property handling of [`fill_fields_at`] but **never** writes
/// `$header` and **never** assigns `t.defs[id].fields` wholesale.
fn append_extension_fields(
    td: &TypeDecl,
    id: StructId,
    _kind: StructKind,
    src: &str,
    t: &mut StructTable,
) {
    let _sg = crate::scope::enter_decl(td);
    let env: TyEnv = &[];
    let _sg = crate::scope::enter_decl(td);
    for m in &td.members {
        if let Member::Field {
            ty,
            name,
            modifiers,
            init,
            ..
        } = m
        {
            // Static fields become module globals (not layout); consts hold no
            // storage. Mirror `fill_fields_at` exactly so an extension `static`
            // field registers its global, then skip the instance layout.
            if modifiers
                .iter()
                .any(|(mo, _)| matches!(mo, Modifier::Static | Modifier::Const))
            {
                if modifiers
                    .iter()
                    .any(|(mo, _)| matches!(mo, Modifier::Static))
                {
                    let fty = lower_ty_env(ty, src, t, env);
                    if matches!(
                        fty,
                        IrType::Bool
                            | IrType::Int { .. }
                            | IrType::Float { .. }
                            | IrType::Ptr
                            | IrType::Ref(_)
                    ) {
                        let sym = format!("{}{}", t.prefixes[id.0 as usize], name.text(src));
                        // N4: a constant initializer becomes the global's.
                        if let Some(e) = init
                            && let Some(c) = const_field_init(e, fty, src)
                        {
                            t.static_inits.insert(sym.clone(), c);
                        }
                        if let Some(el) = pointer_elem_env(ty, src, t, env) {
                            t.static_elems.insert(sym.clone(), el);
                        }
                        if matches!(ty, AstType::Array { .. }) {
                            t.static_arrays.insert(sym.clone());
                        }
                        t.statics.insert(sym, fty);
                    }
                }
                continue;
            }
            let fty = match event_field_ty(m, id, src, t, env) {
                Some(ev) => ev,
                None => lower_ty_env(ty, src, t, env),
            };
            let elem = pointer_elem_env(ty, src, t, env);
            t.field_elems[id.0 as usize].push(elem);
            t.defs[id.0 as usize].fields.push(FieldDef {
                name: name.text(src).to_string(),
                ty: fty,
            });
            // ADD (don't reset) this id's field defaults: the base type's recorded
            // initializers stay, the extension's are appended.
            if let Some(e) = init
                && let Some(c) = const_field_init(e, fty, src)
            {
                t.field_inits
                    .entry(id)
                    .or_default()
                    .push((name.text(src).to_string(), c));
            }
            // N9: any other initializer runs in this extension's `$finit$x…`.
            else if let Some(e) = init
                && !is_default_expr(e, src)
                && !matches!(e, Expr::Ident(q) if q.text(src) == "?")
            {
                let suffix = ext_finit_suffix(td);
                let list = t.field_init_ext.entry(id).or_default();
                match list.iter_mut().find(|(s, _)| *s == suffix) {
                    Some((_, names)) => names.push(name.text(src).to_string()),
                    None => list.push((suffix, vec![name.text(src).to_string()])),
                }
            }
        }
    }
    // Auto-property (a body-less accessor) backing field `{Name}$prop`, same rule
    // as `fill_fields_at`: skip statics and all-computed properties.
    let _sg = crate::scope::enter_decl(td);
    for m in &td.members {
        if let Member::Property {
            ty,
            name,
            accessors,
            modifiers,
            ..
        } = m
        {
            if modifiers
                .iter()
                .any(|(mo, _)| matches!(mo, Modifier::Static))
            {
                continue;
            }
            if !accessors.iter().any(|a| matches!(a.body, MethodBody::None)) {
                continue;
            }
            let pty = lower_ty_env(ty, src, t, env);
            let pelem = pointer_elem_env(ty, src, t, env);
            t.field_elems[id.0 as usize].push(pelem);
            t.defs[id.0 as usize].fields.push(FieldDef {
                name: format!("{}$prop", name.text(src)),
                ty: pty,
            });
        }
    }
}

fn fill_type_struct(td: &TypeDecl, src: &str, t: &mut StructTable) {
    let _sg = crate::scope::enter_decl(td);
    // N12: a plain int-backed enum's methods.
    if td.kind == TypeKind::Enum
        && td.generic_params.is_empty()
        && !t.payload_enums.raw(&crate::scope::reg_name(td, src)).is_some()
    {
        let en = crate::scope::reg_name(td, src);
        let mut ms = Vec::new();
        let _sg = crate::scope::enter_decl(td);
        for m in &td.members {
            if let Member::Method { return_ty, name, params, modifiers, generic_params, .. } = m
                && generic_params.is_empty()
            {
                let has = |k: fn(&Modifier) -> bool| modifiers.iter().any(|(mo, _)| k(mo));
                ms.push(EnumMethod {
                    name: name.text(src).to_string(),
                    sym: format!("$enum.{en}.{}", name.text(src)),
                    is_static: has(|m| matches!(m, Modifier::Static)),
                    is_mut: has(|m| matches!(m, Modifier::Mut)),
                    ret: lower_value_ty(return_ty, src, t, &[]),
                    params: params.iter().map(|p| param_ir_ty(p, src, t, &[])).collect(),
                });
            }
        }
        if !ms.is_empty() {
            t.enum_methods.insert(en, ms);
        }
    }
    // Interfaces are registered (empty `StructDef`) in IT-T1 but their members
    // are filled separately by IT-T2's `fill_iface_members` (into `imethods`,
    // NOT `methods`/`defs`), so skip the ordinary member-fill here: an interface
    // has no `$header`, no instance fields, and its default-bodied methods must
    // NOT land in `methods[iface]` (itables.md §5 T2). Excluding `Interface`
    // keeps T1's StructDef genuinely empty.
    // CB-T0: a non-generic `extension Foo { … }` REOPENS the already-declared
    // `class`/`struct Foo` rather than declaring a new type. Resolve the existing
    // id via `by_name` (never allocate a new one) and merge the extension's
    // members into it — APPENDING ctors/methods/virtuals and ADDING (never
    // replacing) fields, so the base type's fields and their defaults survive.
    // A generic extension (`extension Foo<T>`) follows the monomorph path and is
    // not handled here; an extension whose base type isn't registered in this
    // (standalone) compilation — e.g. `extension LibClassA` lowered without LibA —
    // resolves to `None` and is skipped, exactly as before this task.
    if td.kind == TypeKind::Extension {
        if td.generic_params.is_empty()
            && let Some(&id) = t.by_name.raw(&crate::scope::reg_name(td, src))
        {
            let kind = t.kinds[id.0 as usize];
            if !matches!(kind, StructKind::Interface) {
                fill_extension_at(td, id, kind, src, t);
            }
        }
        let _sg = crate::scope::enter_decl(td);
        for m in &td.members {
            if let Member::Nested(n) = m {
                fill_type_struct(n, src, t);
            }
        }
        return;
    }
    let kind = struct_kind(td)
        .filter(|k| !matches!(k, StructKind::Interface))
        .filter(|_| td.generic_params.is_empty());
    let id = kind.and_then(|_| t.by_name.raw(&crate::scope::reg_name(td, src)).copied());
    if let (Some(kind), Some(id)) = (kind, id) {
        fill_members_at(td, id, kind, &[], src, t, true);
    } else if td.kind == TypeKind::Enum
        && td.generic_params.is_empty()
        && let Some(&id) = t.payload_enums.raw(&crate::scope::reg_name(td, src))
    {
        // A reclassified payload enum: register its methods so `obj.Method()`
        // resolves. Its tagged-union field layout already exists (built in
        // `register_payload_enums`), so don't refill it (`fill_layout = false`).
        fill_members_at(td, id, StructKind::Value, &[], src, t, false);
    }
    let _sg = crate::scope::enter_decl(td);
    for m in &td.members {
        if let Member::Nested(n) = m {
            fill_type_struct(n, src, t);
        }
    }
}

/// A lambda queued for emission: `(symbol, return type, (param name, param
/// type) pairs, body, source)`.
type LambdaEmit<'a> = (String, IrType, Vec<(String, IrType)>, &'a Stmt, &'a str);

/// FV-T6a: an INLINE-arg lambda queued for emission. Unlike [`LambdaEmit`] the
/// param TYPES (and the return type) are unknown at collection — they come from
/// the callee param resolved at the call site (recorded in
/// `StructTable::inline_lambda_sigs`). So this carries only the `$lambdaN`
/// symbol, the lambda's param NAME spans, its body, and the source: the emit
/// pass zips the param names with the recorded `(ret, ptys)` to build the final
/// `(name, ty)` pairs. `(symbol, param name spans, body, source)`.
type InlineLambdaEmit<'a> = (String, &'a [Span], &'a Stmt, &'a str);

/// Collect anonymous lambdas to emit as free functions. Minimal slice:
/// paramless lambdas assigned to a `function R()` local (`function R() f =
/// () => …;`) — the target type gives the signature (no inference/capture).
/// Each gets a `$lambdaN` symbol recorded by span; its body is queued to emit.
fn collect_lambdas<'a>(
    items: &'a [Item],
    src: &'a str,
    structs: &mut StructTable,
    emits: &mut Vec<LambdaEmit<'a>>,
    inline: &mut Vec<InlineLambdaEmit<'a>>,
) {
    for item in items {
        match item {
            Item::Namespace {
                body: Some(body), ..
            } => collect_lambdas(body, src, structs, emits, inline),
            Item::Type(td) => {
                let (e0, i0) = (emits.len(), inline.len());
                let _sg = crate::scope::enter_decl(td);
                for m in &td.members {
                    let body = match m {
                        Member::Method {
                            body: MethodBody::Block(s),
                            ..
                        }
                        | Member::Constructor {
                            body: MethodBody::Block(s),
                            ..
                        }
                        | Member::Destructor {
                            body: MethodBody::Block(s),
                            ..
                        } => Some(s),
                        _ => None,
                    };
                    if let Some(s) = body {
                        collect_lambdas_stmt(s, src, structs, emits, inline);
                    }
                }
                let owner = crate::scope::reg_name(td, src);
                let names: Vec<String> = emits[e0..]
                    .iter()
                    .map(|e| e.0.clone())
                    .chain(inline[i0..].iter().map(|e| e.0.clone()))
                    .collect();
                for n in names {
                    structs.lambda_owner.insert(n, owner.clone());
                }
            }
            _ => {}
        }
    }
}

fn collect_lambdas_stmt<'a>(
    stmt: &'a Stmt,
    src: &'a str,
    structs: &mut StructTable,
    emits: &mut Vec<LambdaEmit<'a>>,
    inline: &mut Vec<InlineLambdaEmit<'a>>,
) {
    match stmt {
        Stmt::Block { stmts, .. } => {
            for s in stmts {
                collect_lambdas_stmt(s, src, structs, emits, inline);
            }
        }
        Stmt::Local {
            ty:
                Some(AstType::Function {
                    return_ty,
                    params: tparams,
                    ..
                }),
            init:
                Some(Expr::Lambda {
                    span,
                    params: lparams,
                    body,
                }),
            ..
        } if lparams.len() == tparams.len() => {
            let name = format!("$lambda{}", structs.lambda_names.len());
            let ret = lower_ty_env(return_ty, src, structs, &[]);
            // Lambda params are untyped; the target `function R(P)` supplies the
            // types. Pair each captured param name with its target type.
            let param_pairs: Vec<(String, IrType)> = lparams
                .iter()
                .zip(tparams.iter())
                .map(|(nspan, t)| {
                    (
                        nspan.text(src).to_string(),
                        lower_ty_env(t, src, structs, &[]),
                    )
                })
                .collect();
            structs.lambda_names.insert(*span, name.clone());
            emits.push((name, ret, param_pairs, &**body, src));
            // The local-init lambda's BODY may itself contain inline-arg lambdas
            // (`function … f = x => xs.Map(y => y + x)`); walk it too.
            collect_lambdas_in_body(body, src, structs, inline);
        }
        // N6: a lambda initializing a named-delegate local (`Func<int32, int32>
        // f = (x) => x + 1;`, or a concrete `Op f = …`) takes its param types
        // from the delegate signature, like the `function` arm above.
        Stmt::Local {
            ty: Some(dty),
            init:
                Some(Expr::Lambda {
                    span,
                    params: lparams,
                    body,
                }),
            ..
        } if delegate_sig_of(dty, src, structs, &[]).is_some_and(|(_, p)| p.len() == lparams.len()) => {
            let (ret, ptys) = delegate_sig_of(dty, src, structs, &[]).unwrap();
            let name = format!("$lambda{}", structs.lambda_names.len());
            let param_pairs: Vec<(String, IrType)> =
                lparams.iter().zip(ptys).map(|(nspan, t)| (nspan.text(src).to_string(), t)).collect();
            structs.lambda_names.insert(*span, name.clone());
            emits.push((name, ret, param_pairs, &**body, src));
            collect_lambdas_in_body(body, src, structs, inline);
        }
        Stmt::If { then, els, .. } => {
            collect_lambdas_stmt(then, src, structs, emits, inline);
            if let Some(e) = els {
                collect_lambdas_stmt(e, src, structs, emits, inline);
            }
        }
        Stmt::While { body, .. }
        | Stmt::DoWhile { body, .. }
        | Stmt::For { body, .. }
        | Stmt::ForEach { body, .. }
        | Stmt::Defer { body, .. } => collect_lambdas_stmt(body, src, structs, emits, inline),
        Stmt::Locals { decls, .. } => {
            for d in decls {
                collect_lambdas_stmt(d, src, structs, emits, inline);
            }
        }
        // IT-T2 (R8): a yielded expression's INLINE lambdas are reached by the
        // `for_each_stmt_expr` pass just below (which now feeds `YieldReturn`'s
        // value to `f`), exactly as `Stmt::Expr`/`Stmt::Return` rely on it. No
        // local-init lambda can appear in a `yield` form, so this arm is a no-op.
        Stmt::YieldReturn { .. } | Stmt::YieldBreak { .. } => {}
        // A statement-scope mixin declaration (MX-T1). Its body is NOT walked
        // for lambdas/local-fns: mixin expansion is MX-T3, and a lambda inside a
        // mixin body is a GATED shape there (`has_lambda_or_localfn`, mixins.md
        // §6). This matches the pre-MX-T1 world exactly — a local mixin was a
        // `Stmt::LocalFunction`, which this walker also never descended into
        // (it fell to the wildcard). Intentional no-op for behavior preservation.
        Stmt::MixinDecl { .. } => {}
        // N13: a lambda inside a local function body.
        Stmt::LocalFunction { body, .. } => collect_lambdas_stmt(body, src, structs, emits, inline),
        _ => {}
    }
    // FV-T6a: after the statement's own (local-init) lambda handling and nested
    // recursion, walk every expression the statement carries for INLINE lambdas
    // in call-arg (or any nested) position. The local-init arm above already
    // inserted its lambda's symbol into `lambda_names`, so the walker's
    // already-collected guard skips it (no double collection).
    for_each_stmt_expr(stmt, &mut |e| collect_lambdas_expr(e, src, structs, inline));
}

/// Walk a lambda BODY (`=> e` expression-body or `=> { … }` block-body) for
/// nested INLINE lambdas (a curried `x => ys.Map(y => x + y)` or a block body
/// whose statements call a HOF with an inline lambda). An expression body is
/// handed straight to [`collect_lambdas_expr`]; a block (or any other) body is
/// driven through [`for_each_stmt_expr`], reaching every expression position.
fn collect_lambdas_in_body<'a>(
    body: &'a Stmt,
    src: &'a str,
    structs: &mut StructTable,
    inline: &mut Vec<InlineLambdaEmit<'a>>,
) {
    match body {
        Stmt::Expr { expr, .. } => collect_lambdas_expr(expr, src, structs, inline),
        other => for_each_stmt_expr(other, &mut |e| collect_lambdas_expr(e, src, structs, inline)),
    }
}

/// Invoke `f` on each *direct* top-level expression a statement carries (its
/// init/cond/value/call exprs), and recurse into nested statements so the whole
/// method body is covered. This is the driver behind FV-T6a's inline-lambda
/// collection: it reaches every expression position where a lambda could appear
/// as a (possibly nested) call argument. Statements that only contain other
/// statements (blocks, loops, if) recurse; statements with expressions feed
/// them to `f` (which then walks each expression tree).
fn for_each_stmt_expr<'a>(stmt: &'a Stmt, f: &mut dyn FnMut(&'a Expr)) {
    match stmt {
        Stmt::Block { stmts, .. } => {
            for s in stmts {
                for_each_stmt_expr(s, f);
            }
        }
        Stmt::Locals { decls, .. } => {
            for d in decls {
                for_each_stmt_expr(d, f);
            }
        }
        Stmt::Local { init: Some(e), .. } => f(e),
        Stmt::Expr { expr, .. } => f(expr),
        Stmt::Return { value: Some(e), .. } => f(e),
        Stmt::If {
            cond, then, els, ..
        } => {
            f(cond);
            for_each_stmt_expr(then, f);
            if let Some(e) = els {
                for_each_stmt_expr(e, f);
            }
        }
        Stmt::While { cond, body, .. } | Stmt::DoWhile { cond, body, .. } => {
            f(cond);
            for_each_stmt_expr(body, f);
        }
        Stmt::For {
            init,
            init_extra,
            cond,
            update,
            update_extra,
            body,
            ..
        } => {
            if let Some(i) = init {
                for_each_stmt_expr(i, f);
            }
            for s in init_extra {
                for_each_stmt_expr(s, f);
            }
            if let Some(c) = cond {
                f(c);
            }
            if let Some(u) = update {
                f(u);
            }
            for u in update_extra {
                f(u);
            }
            for_each_stmt_expr(body, f);
        }
        Stmt::ForEach { iter, body, .. } => {
            f(iter);
            for_each_stmt_expr(body, f);
        }
        Stmt::Defer { body, .. } => for_each_stmt_expr(body, f),
        // IT-T2 (R8): feed the yielded expression to `f` (mirrors `Stmt::Return`'s
        // value), so an inline lambda / generic call inside `yield return f(x =>
        // …)` is reached by every `for_each_stmt_expr`-driven collector (e.g.
        // inline-lambda collection). `yield break;` carries no expression.
        Stmt::YieldReturn { value, .. } => f(value),
        Stmt::YieldBreak { .. } => {}
        // A statement-scope mixin (MX-T1): its body's expressions are NOT fed to
        // `f`. Matches the pre-MX-T1 local mixin (`Stmt::LocalFunction`), which
        // this driver also skipped. Mixin-body walking is MX-T3. Intentional.
        Stmt::MixinDecl { .. } => {}
        _ => {}
    }
}

/// FV-T6a: walk an expression tree and assign a `$lambdaN` symbol to every
/// INLINE `Expr::Lambda` found in a (possibly nested) call-argument or any other
/// sub-expression position — recording it for emission with its param types
/// filled in later (T6b, from the resolved callee sig). An `Expr::Lambda` that
/// ALREADY has a symbol (the local-init shape handled by the `Stmt::Local` arm)
/// is skipped via the `lambda_names` guard, so there is no double collection.
/// The walk descends into both `Expr::Call` and `Expr::Generic` argument lists
/// (and through every other expression form), so a lambda arg anywhere — to a
/// bare/qualified/instance generic method (`xs.Map<int32>(x => …)`) or a plain
/// method — is found.
fn collect_lambdas_expr<'a>(
    e: &'a Expr,
    src: &'a str,
    structs: &mut StructTable,
    inline: &mut Vec<InlineLambdaEmit<'a>>,
) {
    match e {
        Expr::Lambda {
            span, params, body, ..
        } => {
            // Skip a lambda already collected by the local-init pre-pass (its
            // span is in `lambda_names`); only an as-yet-unknown inline lambda
            // gets a fresh symbol here.
            if !structs.lambda_names.contains_key(span) {
                let name = format!("$lambda{}", structs.lambda_names.len());
                structs.lambda_names.insert(*span, name.clone());
                inline.push((name, params.as_slice(), &**body, src));
            }
            // A lambda body may nest further inline lambdas (e.g. a curried
            // `x => ys.Map(y => x + y)`); walk it.
            collect_lambdas_in_body(body, src, structs, inline);
        }
        Expr::Call { callee, args, .. } => {
            collect_lambdas_expr(callee, src, structs, inline);
            for a in args {
                collect_lambdas_expr(a, src, structs, inline);
            }
        }
        // A mixin call (MX-T1) mirrors the old `Call`/`Generic` it replaced:
        // walk the callee and every arg so an inline lambda in a mixin-call arg
        // position (`Foo!(x => …)`) is still collected — behavior-preserving.
        // `type_args` are TYPES, never expressions (like `Generic.args`), so
        // they carry no lambda. (A lambda *inside a mixin body* is a separate,
        // GATED concern handled in MX-T3 — mixins.md §6.)
        Expr::MixinCall { callee, args, .. } => {
            collect_lambdas_expr(callee, src, structs, inline);
            for a in args {
                collect_lambdas_expr(a, src, structs, inline);
            }
        }
        // `Generic.args` are TYPES, never expressions — only the base can carry a
        // lambda (it won't, but stay uniform). The lambda lives in the enclosing
        // `Call`'s arg list, walked above.
        Expr::Generic { base, .. } => {
            collect_lambdas_expr(base, src, structs, inline);
        }
        Expr::Paren { inner, .. } => collect_lambdas_expr(inner, src, structs, inline),
        Expr::Member { base, .. } => collect_lambdas_expr(base, src, structs, inline),
        Expr::Unary { operand, .. }
        | Expr::Prefix { operand, .. }
        | Expr::Cast { operand, .. }
        | Expr::PostInc { operand, .. }
        | Expr::PostDec { operand, .. } => collect_lambdas_expr(operand, src, structs, inline),
        Expr::Binary { lhs, rhs, .. } => {
            collect_lambdas_expr(lhs, src, structs, inline);
            collect_lambdas_expr(rhs, src, structs, inline);
        }
        Expr::Assign { target, value, .. } => {
            collect_lambdas_expr(target, src, structs, inline);
            collect_lambdas_expr(value, src, structs, inline);
        }
        Expr::Ternary {
            cond, then, els, ..
        } => {
            collect_lambdas_expr(cond, src, structs, inline);
            collect_lambdas_expr(then, src, structs, inline);
            collect_lambdas_expr(els, src, structs, inline);
        }
        Expr::Index { base, args, .. } => {
            collect_lambdas_expr(base, src, structs, inline);
            for a in args {
                collect_lambdas_expr(a, src, structs, inline);
            }
        }
        Expr::Initializer { base, entries, .. } => {
            collect_lambdas_expr(base, src, structs, inline);
            for ent in entries {
                collect_lambdas_expr(ent, src, structs, inline);
            }
        }
        Expr::Tuple { elems, .. } => {
            for el in elems {
                collect_lambdas_expr(el, src, structs, inline);
            }
        }
        Expr::Named { value, .. } => collect_lambdas_expr(value, src, structs, inline),
        _ => {}
    }
}

/// A local (nested) function queued for emission as a free function:
/// `(symbol, return type, params, body, src)`.
type LocalFnEmit<'a> = (String, IrType, &'a [AstParam], &'a Stmt, &'a str, Option<(IrType, Vec<IrType>)>);

/// Collect non-generic local functions across all method bodies, assigning each
/// a unique `$localfn{N}` symbol (recorded by name span so the call site and the
/// emit pass agree) and queuing it for emission. Mirrors `collect_lambdas`.
fn collect_local_fns<'a>(
    items: &'a [Item],
    src: &'a str,
    structs: &mut StructTable,
    emits: &mut Vec<LocalFnEmit<'a>>,
) {
    for item in items {
        match item {
            Item::Namespace {
                body: Some(body), ..
            } => collect_local_fns(body, src, structs, emits),
            Item::Type(td) => {
                let _sg = crate::scope::enter_decl(td);
                for m in &td.members {
                    let body = match m {
                        Member::Method {
                            body: MethodBody::Block(s),
                            ..
                        }
                        | Member::Constructor {
                            body: MethodBody::Block(s),
                            ..
                        }
                        | Member::Destructor {
                            body: MethodBody::Block(s),
                            ..
                        } => Some(s),
                        _ => None,
                    };
                    if let Some(s) = body {
                        collect_local_fns_stmt(s, src, structs, emits);
                    }
                }
            }
            _ => {}
        }
    }
}

fn collect_local_fns_stmt<'a>(
    stmt: &'a Stmt,
    src: &'a str,
    structs: &mut StructTable,
    emits: &mut Vec<LocalFnEmit<'a>>,
) {
    match stmt {
        Stmt::Block { stmts, .. } => {
            for s in stmts {
                collect_local_fns_stmt(s, src, structs, emits);
            }
        }
        Stmt::LocalFunction {
            return_ty,
            name,
            generic_params,
            params,
            body,
            ..
        } if generic_params.is_empty() => {
            let sym = format!("$localfn{}", structs.local_fn_syms.len());
            // N13: a delegate/`function` return is the `$Func` value.
            let ret = lower_value_ty(return_ty, src, structs, &[]);
            let rsig = ret_fn_sig_of_ty(return_ty, src, structs, &[]);
            structs.local_fn_syms.insert(*name, sym.clone());
            emits.push((sym, ret, params, &**body, src, rsig));
            // A local function's own body may contain nested locals.
            collect_local_fns_stmt(body, src, structs, emits);
        }
        Stmt::If { then, els, .. } => {
            collect_local_fns_stmt(then, src, structs, emits);
            if let Some(e) = els {
                collect_local_fns_stmt(e, src, structs, emits);
            }
        }
        Stmt::While { body, .. }
        | Stmt::DoWhile { body, .. }
        | Stmt::For { body, .. }
        | Stmt::ForEach { body, .. }
        | Stmt::Defer { body, .. } => collect_local_fns_stmt(body, src, structs, emits),
        // IT-T2 (R8): a `yield` form carries only an expression (no statement),
        // so it can host no local-function declaration. No-op.
        Stmt::YieldReturn { .. } | Stmt::YieldBreak { .. } => {}
        // A statement-scope mixin (MX-T1). Its body is NOT collected for local
        // functions: mixin expansion is MX-T3, where a local-fn inside a mixin
        // body is a GATED shape (`has_lambda_or_localfn`, mixins.md §6). The
        // pre-MX-T1 local mixin was a `Stmt::LocalFunction` this walker also
        // never recursed into (it fell to the wildcard). Intentional no-op.
        Stmt::MixinDecl { .. } => {}
        _ => {}
    }
}

// ---------------------------------------------------------------------------
// MX-T2: mixin collection. Walks every type's `Member::Mixin` and every method
// body's `Stmt::MixinDecl` (local mixins), recording each into `t.mixins` keyed
// by mixin NAME (mixins.md §3.2). Collection ONLY — nothing is expanded (MX-T3
// reads this registry). Behavior-preserving.
// ---------------------------------------------------------------------------

/// Walk `items` recording every declared mixin into `t.mixins`. `prefix` mirrors
/// the type-name prefix the rest of `build` uses (for nested types); `src_file`
/// is the index into `t.srcs` of THIS file (set by the caller in file-slice
/// order). Recurses into namespaces and nested types so a mixin declared in
/// `Outer.Inner` is reached; also descends into method/ctor/dtor *block* bodies
/// to collect local mixins (`Stmt::MixinDecl`).
fn collect_mixins(items: &[Item], prefix: &str, src_file: usize, src: &str, t: &mut StructTable) {
    for item in items {
        match item {
            Item::Namespace {
                body: Some(body), ..
            } => collect_mixins(body, prefix, src_file, src, t),
            Item::Type(td) => collect_mixins_type(td, prefix, src_file, src, t),
            _ => {}
        }
    }
}

/// Collect mixins declared in (or under) a single type declaration: its member
/// mixins (owner = this type's id), local mixins inside its method bodies (owner
/// = None), and recursively its nested types.
fn collect_mixins_type(td: &TypeDecl, prefix: &str, src_file: usize, src: &str, t: &mut StructTable) {
    let _sg = crate::scope::enter_decl(td);
    let new_prefix = format!("{prefix}{}.", td.name.text(src));
    // The declaring type's id, if it is a registered (non-generic) type. A
    // member mixin on a generic type (uninstantiated) or an unregistered type
    // gets `owner = None` — still collected, just owner-less (MX-T3 gates
    // generic mixins anyway). Resolving by simple name matches how the rest of
    // collection keys non-generic types.
    let owner = t.by_name.raw(&crate::scope::reg_name(td, src)).copied();
    let _sg = crate::scope::enter_decl(td);
    for m in &td.members {
        match m {
            Member::Mixin {
                name,
                generic_params,
                params,
                body,
                ..
            } => {
                record_mixin(
                    name.text(src).to_string(),
                    owner,
                    generic_params,
                    params,
                    body.clone(),
                    src_file,
                    src,
                    t,
                );
            }
            // Descend into a member method/ctor/dtor BLOCK body for any local
            // mixins (`Stmt::MixinDecl`) declared inside it.
            Member::Method {
                body: MethodBody::Block(s),
                ..
            }
            | Member::Constructor {
                body: MethodBody::Block(s),
                ..
            }
            | Member::Destructor {
                body: MethodBody::Block(s),
                ..
            } => collect_mixins_stmt(s, src_file, src, t),
            // A property accessor body can also host a local mixin.
            Member::Property { accessors, .. } => {
                for a in accessors {
                    if let MethodBody::Block(s) = &a.body {
                        collect_mixins_stmt(s, src_file, src, t);
                    }
                }
            }
            // A nested type declares its own (member/local) mixins.
            Member::Nested(n) => collect_mixins_type(n, &new_prefix, src_file, src, t),
            _ => {}
        }
    }
}

/// Walk a statement tree collecting local mixins (`Stmt::MixinDecl`). A local
/// mixin is owner-less (`owner = None`); its body is itself a `Stmt`, wrapped as
/// a `MethodBody::Block` so the registry is uniform with member mixins. Recurses
/// into nested statement scopes (blocks/loops/if) AND into a local mixin's own
/// body (a local mixin may nest another).
fn collect_mixins_stmt(stmt: &Stmt, src_file: usize, src: &str, t: &mut StructTable) {
    match stmt {
        Stmt::MixinDecl {
            name,
            generic_params,
            params,
            body,
            ..
        } => {
            // A `Stmt::MixinDecl.body` is a `Box<Stmt>` (block or a `=> expr`
            // wrapped as `Stmt::Expr`). Mirror member-mixin storage: a block
            // stays a block; a bare-expr statement becomes a `MethodBody::Expr`
            // so the `=> expr` yield form is uniform across member/local mixins.
            let mb = match &**body {
                Stmt::Expr { expr, .. } => MethodBody::Expr(expr.clone()),
                other => MethodBody::Block(other.clone()),
            };
            record_mixin(
                name.text(src).to_string(),
                None,
                generic_params,
                params,
                mb,
                src_file,
                src,
                t,
            );
            // A local mixin's body may itself host another local mixin.
            collect_mixins_stmt(body, src_file, src, t);
        }
        Stmt::Block { stmts, .. } => {
            for s in stmts {
                collect_mixins_stmt(s, src_file, src, t);
            }
        }
        Stmt::Locals { decls, .. } => {
            for d in decls {
                collect_mixins_stmt(d, src_file, src, t);
            }
        }
        Stmt::If { then, els, .. } => {
            collect_mixins_stmt(then, src_file, src, t);
            if let Some(e) = els {
                collect_mixins_stmt(e, src_file, src, t);
            }
        }
        Stmt::While { body, .. }
        | Stmt::DoWhile { body, .. }
        | Stmt::For { body, .. }
        | Stmt::ForEach { body, .. }
        | Stmt::Defer { body, .. } => collect_mixins_stmt(body, src_file, src, t),
        Stmt::LocalFunction { body, .. } => collect_mixins_stmt(body, src_file, src, t),
        // IT-T2 (R8): a `yield` form carries only an expression and can host no
        // statement-scope mixin declaration. No-op.
        Stmt::YieldReturn { .. } | Stmt::YieldBreak { .. } => {}
        _ => {}
    }
}

/// Record one mixin into `t.mixins` (keyed by name), computing the two gate
/// flags from its body. Shared by member mixins and local mixins.
#[allow(clippy::too_many_arguments)]
fn record_mixin(
    name: String,
    owner: Option<StructId>,
    generic_params: &[GenericParam],
    params: &[AstParam],
    body: MethodBody,
    src_file: usize,
    src: &str,
    t: &mut StructTable,
) {
    let gparams: Vec<String> = generic_params
        .iter()
        .map(|g| g.name.text(src).to_string())
        .collect();
    let mparams: Vec<MixinParam> = params
        .iter()
        .map(|p| {
            let kind = mixin_param_kind(p);
            MixinParam {
                name: p.name.map(|n| n.text(src).to_string()).unwrap_or_default(),
                kind,
                // A `var` param (`VarInfer`) has an inferred type — store `None`.
                // Every other param keeps its declared type (owned clone).
                ty: match kind {
                    MixinParamKind::VarInfer => None,
                    _ => Some(p.ty.clone()),
                },
            }
        })
        .collect();
    let has_lambda_or_localfn = body_has_lambda_or_localfn(&body);
    let yields_place = body_yields_place(&body);
    t.mixins.entry(name.clone()).or_default().push(MixinDef {
        name,
        owner,
        generic_params: gparams,
        params: mparams,
        body,
        src_file,
        has_lambda_or_localfn,
        yields_place,
    });
}

/// Classify a mixin parameter's nature (mixins.md §3.2). A `var`-typed param with
/// no modifier is `VarInfer`; `ref`/`out` modifiers map to `ByRef`/`Out`; an
/// ordinary declared-type param is `ByValue`.
fn mixin_param_kind(p: &AstParam) -> MixinParamKind {
    match p.modifier.map(|(m, _)| m) {
        Some(ParamModifier::Ref) => MixinParamKind::ByRef,
        Some(ParamModifier::Out) => MixinParamKind::Out,
        // `mut`/`in`/`params`/`this` modifiers — treat as by-value for v1
        // collection (MX-T3 gates anything it can't bind). A `var` type with no
        // modifier is the inferred form.
        _ if matches!(p.ty, AstType::Var(_)) => MixinParamKind::VarInfer,
        _ => MixinParamKind::ByValue,
    }
}

/// Whether a mixin body contains a lambda (`Expr::Lambda`) or a local function
/// (`Stmt::LocalFunction`) anywhere — the `has_lambda_or_localfn` GATED shape for
/// MX-T3 (mixins.md §3.8/§6: `MixB`'s inner `void AddIt()`, a lambda calling
/// `ToScopeCStr!()`). Reuses [`for_each_stmt_expr`] (the inline-lambda driver) to
/// reach every expression position, plus a small statement walk for the
/// local-function shape.
fn body_has_lambda_or_localfn(body: &MethodBody) -> bool {
    match body {
        MethodBody::Expr(e) => expr_has_lambda(e),
        MethodBody::Block(s) => stmt_has_lambda_or_localfn(s),
        MethodBody::None => false,
    }
}

fn stmt_has_lambda_or_localfn(stmt: &Stmt) -> bool {
    // A local function anywhere in the body trips the flag directly.
    if stmt_contains_localfn(stmt) {
        return true;
    }
    // A lambda anywhere in any expression position trips it too. `for_each_stmt_expr`
    // reaches every direct/nested expression of the statement tree; each is walked
    // for a (possibly nested) `Expr::Lambda`.
    let mut found = false;
    for_each_stmt_expr(stmt, &mut |e| {
        if expr_has_lambda(e) {
            found = true;
        }
    });
    found
}

/// Recursively test whether a statement tree contains a `Stmt::LocalFunction`.
fn stmt_contains_localfn(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::LocalFunction { .. } => true,
        Stmt::Block { stmts, .. } => stmts.iter().any(stmt_contains_localfn),
        Stmt::Locals { decls, .. } => decls.iter().any(stmt_contains_localfn),
        Stmt::If { then, els, .. } => {
            stmt_contains_localfn(then) || els.as_deref().is_some_and(stmt_contains_localfn)
        }
        Stmt::While { body, .. }
        | Stmt::DoWhile { body, .. }
        | Stmt::For { body, .. }
        | Stmt::ForEach { body, .. }
        | Stmt::Defer { body, .. } => stmt_contains_localfn(body),
        _ => false,
    }
}

/// Recursively test whether an expression tree contains an `Expr::Lambda`.
fn expr_has_lambda(e: &Expr) -> bool {
    match e {
        Expr::Lambda { .. } => true,
        Expr::Paren { inner, .. } | Expr::Member { base: inner, .. } => expr_has_lambda(inner),
        Expr::Unary { operand, .. }
        | Expr::Prefix { operand, .. }
        | Expr::Cast { operand, .. }
        | Expr::PostInc { operand, .. }
        | Expr::PostDec { operand, .. } => expr_has_lambda(operand),
        Expr::Binary { lhs, rhs, .. } => expr_has_lambda(lhs) || expr_has_lambda(rhs),
        Expr::Assign { target, value, .. } => expr_has_lambda(target) || expr_has_lambda(value),
        Expr::Ternary {
            cond, then, els, ..
        } => expr_has_lambda(cond) || expr_has_lambda(then) || expr_has_lambda(els),
        Expr::Call { callee, args, .. } | Expr::MixinCall { callee, args, .. } => {
            expr_has_lambda(callee) || args.iter().any(expr_has_lambda)
        }
        Expr::Generic { base, .. } => expr_has_lambda(base),
        Expr::Index { base, args, .. } => {
            expr_has_lambda(base) || args.iter().any(expr_has_lambda)
        }
        Expr::Initializer { base, entries, .. } => {
            expr_has_lambda(base) || entries.iter().any(expr_has_lambda)
        }
        Expr::Tuple { elems, .. } => elems.iter().any(expr_has_lambda),
        Expr::Named { value, .. } => expr_has_lambda(value),
        _ => false,
    }
}

/// Whether the body's trailing YIELDED expression is a place (`ref …`) — the
/// `yields_place` lvalue-yield GATED shape for MX-T3 (mixins.md §3.8: `GetRef!`'s
/// body yields `ref a`). The yield is the operand of a `=> expr` body, or a
/// block body's trailing bare `Stmt::Expr` (the block-trailing-yield form,
/// §3.5). A `..`-chained yield (`Unwrap!(svRes)..Trim()`) is NOT a `ref`-place
/// here; v1 detects only the explicit `ref` form (the other lvalue shapes are
/// gated by other predicates in MX-T3).
fn body_yields_place(body: &MethodBody) -> bool {
    let trailing = match body {
        MethodBody::Expr(e) => Some(e),
        MethodBody::Block(Stmt::Block { stmts, .. }) => match stmts.last() {
            Some(Stmt::Expr { expr, .. }) => Some(expr),
            _ => None,
        },
        _ => None,
    };
    matches!(
        trailing,
        Some(Expr::Prefix {
            kw: PrefixKw::Ref,
            ..
        })
    )
}

// ════════════════════════════════════════════════════════════════════════════
// MX-T2.5 — the strict expansion gate (mixins.md §3.8). The safety mechanism for
// R7: when MX-T3 turns expansion ON, it fires on EVERY `Name!(…)` call site,
// including the dense `Mixins.bf` verify-corpus fixture. Any shape v1 cannot
// correctly splice MUST fall back to the EXISTING verifiable path (the `_ => {}`
// statement skip at the `Stmt::MixinDecl` arm / the synthetic-`Call`
// unresolved-default in the `Expr::MixinCall` arm) — never to novel broken IR.
// [`mixin_expandable`] is that pure classifier: it returns `Expandable` ONLY for
// the shapes mixins.md §3.8 lists as v1-supported, and a `MixinDecline::*` reason
// for everything else. MX-T3's `expand_mixin` calls it first and returns `None`
// (declines to expand) on any decline, leaving the existing path untouched.
//
// ── `Mixins.bf` shape-by-shape disposition (the contract for MX-T3) ──────────
// Each construct in `beef-tests/feature-suite/src/Mixins.bf`, classified against
// mixins.md §3.8. "expand" = `mixin_expandable` returns `Expandable`; "DECLINE
// (reason)" = it returns that `MixinDecline` variant → MX-T3 falls back.
//
//  Declaration / call site (Mixins.bf line)        | v1 disposition (§3.8)
//  ------------------------------------------------|---------------------------------
//  `MixNums!(3,5)` stmt/expr value (block-yield)   | EXPAND — the model case.
//  `const int cVal = MixNums!(3,5)` (L13)          | DECLINE(ConstOrComptimeContext)
//      — a `MixinCall` is not a constant literal, so `const_field_init` never
//      captures it (it degrades as a non-constant init does TODAY, before any
//      expansion); MX-T3 also never reaches this site via `expr`. Belt-and-
//      braces: the const/comptime context flag declines it if it ever does.
//  `mc.MixA!(10)` (L183) — `var` param, writes `mA` | DECLINE(FreeNameInBody)
//      — the body assigns the OWNER FIELD (`mA += addTo;`); `mA` is a bare free
//      name (not the param `addTo`, not a body-local), the §3.4 caller-scope
//      hazard. (§3.8 gates this var write-back form either way; the precise
//      signal here is the free name `mA`, not a param assignment.)
//  `mc.MixB!(10)` (L185) — local fn in body         | DECLINE(LambdaOrLocalFn)
//      — `has_lambda_or_localfn` (the inner `void AddIt()`).
//  `MixClass.MixC!(30)` (L186) — `var`-value yield  | DECLINE(FreeNameInBody)
//      — body is `val + sA`; `val` is the param but `sA` is a bare STATIC-field
//      free name, and the mixin is `static` (call site `has_this == false`).
//      v1 free-identifier hygiene (§3.4) resolves bare names in the CALLER scope;
//      `sA` is not a caller local → unresolved. §3.8 lists MixC as "expand if
//      simple", but a bare member free name is exactly the §3.4 hazard, so v1
//      DECLINEs (R7: declining is always safe — the existing path stands).
//  `GetVal!(int val1)` (L189) — `var` param, `a=123`| DECLINE(VarWriteBackBody)
//      — write-back through the arg-introduced local; out/write-back deferred.
//  `GetVal2!(var val2)` (L191) — `out int a`        | DECLINE(UnsupportedParamKind)
//      — `out` param (`MixinParamKind::Out`); out write-back deferred.
//  `CircularMixin!(test)` (L206), `CircularMixin!(k)`| DECLINE(Generic)
//      `CircularMixin!(*v)` (L70-71, recursion)      — `generic_params` non-empty;
//      recursion is reached only via the generic body, also gated by depth in T3.
//  `DisposeIt!(dc)` (L210) — `DisposeIt<T>`          | DECLINE(Generic)
//  `SelfOuter.Test!(val)` (L109) `Test<T>`/`Test`    | DECLINE(Generic) for the
//      `<T>` overloads; the non-generic `Test(Type value)` is an empty body — but
//      every call site here is the generic dispatch, so DECLINE(Generic) (and the
//      call carries no resolvable target → existing path).
//  `SelfOuter.Test2!(val)` (L123) `Test2<T>`         | DECLINE(Generic)
//  `Helper<T>.Pop!<int>()` (L131), `Pop!<float>()`   | DECLINE(Generic) — explicit
//      (L253) — `Pop<TVal>` generic + `!<…>` type-args   `type_args` AND generic def.
//  `ExtendSpan!(arr,30,4)` (L178) — `ExtendSpan<T>`  | DECLINE(Generic) — and the
//      body uses `scope:mixin` (a further-gated shape; Generic fires first).
//  lambda `(sv) => { CheckStr(sv.ToScopeCStr!()); }`  | DECLINE(LambdaOrLocalFn)
//      (L199-202) — `ToScopeCStr!()` is invoked INSIDE a lambda; the call site
//      sits in a lambda body. (Also `ToScopeCStr` is a corlib/cross-file mixin in
//      practice → cross-file gate; either way DECLINE.)
//  `AppendAndNullify!(str0)` (L236) — local mixin,    | DECLINE(VarWriteBackBody)
//      writes through `str` (`str.Append; str = null;`)  — write-back through the
//      by-value param's binding; reassigning the param is the write-back shape.
//  `GetRef!(b) += 200` (L241) — yields `ref a`        | DECLINE(YieldsPlace)
//      — `yields_place`; the lvalue-yield shape.
//  `Unwrap!(svRes)..Trim()` (L249) — `..`-chain on    | DECLINE(YieldsPlace-ish)
//      the yield — `res.Value` is an lvalue place used  Actually: `Unwrap`'s body
//      `res.Value` is NOT a `ref`-prefixed yield, so `yields_place` is FALSE for
//      it; but `Unwrap(var res)` reassigns nothing → it would classify as the
//      simple var-value yield. The `..`-cascade is a CALL-SITE construct, not a
//      mixin-body shape, so the predicate cannot see it. v1 declines `Unwrap`
//      via the `var res` + member-yield + the cascade being an unsupported
//      call-site context: MX-T3's expression path requires a plain target; the
//      `..`-cascade target is gated. Documented as UncascadedExprContext (the
//      call-site predicate MX-T3 supplies) — see `MixinCallSite::cascade`.
//
// Net: of the 21 distinct mixin constructs in Mixins.bf, ZERO are v1-expandable
// in the fixture as written — every one hits a §3.8 gate. So when MX-T3 turns
// expansion on, `Mixins.bf` is expanded NOWHERE and stays byte-for-byte on the
// existing verifiable path → the 100%-clean-verify ratchet (R7) holds by
// construction. (The model `EXPAND` case — a simple non-generic stmt/expr mixin
// with no var-write-back, no place-yield, no lambda — is exercised by MX-T3's
// NEW run-corpus programs, not by this fixture.)

/// MX-T2.5: why a mixin call site is NOT expandable in v1 (mixins.md §3.8). Each
/// variant maps to a row of the disposition table above. `mixin_expandable`
/// returns `Ok(())`-shaped `Expandable` or one of these; MX-T3 treats any decline
/// as "return `None`, fall back to the existing verifiable path."
//
// MX-T3 is the consumer (it calls `mixin_expandable` from `expand_mixin`). Until
// then this is classification-only data, unread by lowering — mirrors how MX-T2's
// `MixinDef` fields are `#[allow(dead_code)]` pending their MX-T3 consumer.
#[allow(dead_code)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum MixinDecline {
    /// The def is generic (`generic_params` non-empty) or the call supplies
    /// `type_args` (`Name!<T>(…)`). §3.8: generic mixins deferred to MX-T7.
    Generic,
    /// The body contains a lambda or local function (`has_lambda_or_localfn`).
    /// §3.8/§6: the uncollected-span `undef` miscompile hazard — deferred.
    LambdaOrLocalFn,
    /// The body's trailing yield is a place (`ref …`, `yields_place`). §3.8:
    /// lvalue-yielding mixins deferred to MX-T7.
    YieldsPlace,
    /// A param kind v1 cannot bind: `ByRef` or `Out` (write-back). §3.8: out /
    /// write-back deferred; v1 supports only `ByValue` + limited `VarInfer`.
    UnsupportedParamKind,
    /// A `var`/by-value param whose body ASSIGNS BACK through it (its root is the
    /// assignment target — `GetVal`'s `a = 123;`, `AppendAndNullify`'s
    /// `str = null;`). §3.8: gated unless the simple var-value form. v1 cannot
    /// prove single-assignment / write-back safety. (Assigning a caller field via
    /// a free name — `MixA`'s `mA += addTo` — is `FreeNameInBody` instead.)
    VarWriteBackBody,
    /// The body references `this` explicitly while the caller is static
    /// (`call.has_this == false`). §3.4 static-caller guard: `Expr::This` would
    /// otherwise yield `undef(Ptr)`. Declined.
    ReferencesThisStatically,
    /// The body references a bare identifier that is neither a param nor a
    /// body-local — a FREE NAME that v1 resolves in the CALLER scope (§3.4). If
    /// it names an owner field/static (`MixC`'s `sA`) the caller scope has no
    /// such local → unresolved. Conservatively declined (the simple v1 mixins
    /// reference only their params).
    FreeNameInBody,
    /// The mixin is declared in a different file than the call site (v1 =
    /// same-file only; §3.8/§10 cross-file deferred to MX-T7).
    CrossFile,
    /// The call site is a const initializer or inside a `[Comptime]` body. §3.8:
    /// comptime/const mixins deferred to MX-T8 (degrade as a non-constant init).
    ConstOrComptimeContext,
    /// The call site is an expression-mixin used as the target of a `..`-cascade
    /// (`Unwrap!(svRes)..Trim()`) — an unsupported expression context in v1
    /// (the cascade needs a stable place target the v1 result-slot model can't
    /// provide). §3.8 lvalue/cascade row.
    CascadeTarget,
    /// The expanded depth would exceed `MIXIN_MAX_DEPTH` (recursion guard). §3.8
    /// `CircularMixin!` recursion; also covered by `Generic` here but kept
    /// distinct so MX-T3's depth check has a reason to report.
    DepthExceeded,
}

/// MX-T3 expansion-depth ceiling (mixins.md §3.6/§10): a self/mutually-recursive
/// mixin chain is bounded; on overflow the gate declines (graceful skip). Defined
/// here so the predicate and MX-T3's `MixinFrame` share one constant.
const MIXIN_MAX_DEPTH: usize = 64;

/// MX-T3: one active mixin splice on the `Lowerer.mixin_stack` (mixins.md §3.3
/// step 3 / §3.6). The stack tracks the live splice chain so the depth guard can
/// bound recursion (`depth <= MIXIN_MAX_DEPTH`) and so the unconditional
/// post-splice truncation (R5) can restore the pre-splice stack length even when
/// the body escaped via `return`/`break`/`continue` (the §3.6 desync fix).
//
// MX-T4 now CONSUMES the caller snapshots: after the splice `expand_mixin` reads
// the frame back to (1) assert `ret_ty` is unchanged — proving a body `return`
// coerced to the CALLER's return type (escape targets caller, not a callee) — and
// (2) restore `self.loops` to `caller_loops_len` (R5 defensive loop-depth
// restore). The empty-loop guard reads `self.loops` directly (== the same
// snapshot). The `depth` field documents the splice nesting; the guard bounds it
// via `mixin_stack.len()` so the field itself is unread — kept for diagnostics.
#[allow(dead_code)] // `depth` is documentation-only; the guard reads `.len()`.
#[derive(Clone, Copy)]
struct MixinFrame {
    /// The caller's `ret_ty` at the splice point — a `return` inside the body
    /// coerces to THIS (it's the live caller's, reused as-is). Snapshotted for
    /// MX-T4 escape verification; not mutated by the splice.
    caller_ret_ty: IrType,
    /// The caller's `loops` depth at the splice point — a `break`/`continue`
    /// inside the body targets `self.loops.last()` (the caller's innermost loop).
    /// Snapshotted for MX-T4's empty-loop guard verification.
    caller_loops_len: usize,
    /// The nesting depth of this splice (1 at the outermost mixin call, +1 per
    /// nested `Name!(…)` inside a spliced body). Bounded by `MIXIN_MAX_DEPTH`.
    depth: usize,
}

/// MX-T2.5: the call-site facts the strict gate needs that are NOT on the
/// `MixinDef` (those come from collection). MX-T3 fills this from the live
/// `Lowerer` + the `Expr::MixinCall` node when it reaches a call site; the
/// predicate is pure over `(def, call)`.
//
// MX-T3 constructs this at each `Expr::MixinCall`; unused until then.
#[allow(dead_code)]
#[derive(Clone, Copy)]
struct MixinCallSite {
    /// `true` if the `Name!<T>(…)` form supplied explicit type args. Combined
    /// with `def.generic_params` to detect the generic shape.
    has_type_args: bool,
    /// The number of arguments at the call site (v1 resolves overloads by arity;
    /// a mismatch is not expandable — fall back).
    arg_count: usize,
    /// `true` if the caller has a `this` (instance context). `false` in a static
    /// method — the static-caller `this` guard (§3.4).
    has_this: bool,
    /// The `srcs` index of the file the CALL site is in. v1 expands only when it
    /// equals `def.src_file` (same-file gate, §3.8/§10).
    caller_src_file: usize,
    /// `true` if the call is in a const initializer or `[Comptime]` body (§3.8
    /// comptime/const gate).
    in_const_or_comptime: bool,
    /// `true` if the expression-mixin call is the target of a `..`-cascade
    /// (`Unwrap!(x)..Trim()`) — an unsupported expression context (§3.8).
    cascade: bool,
}

/// MX-T2.5: the pure strict-expansion-gate predicate (mixins.md §3.8). Returns
/// `Ok(())` (encoded as `Result<(), MixinDecline>`) ONLY for the shapes v1
/// (MX-T3's first slice) can correctly splice; otherwise the `MixinDecline`
/// reason. **No side effects, no IR** — a classification only. MX-T3 calls this
/// first in `expand_mixin` and, on any `Err`, returns `None` so the caller falls
/// through to the EXISTING verifiable path (R7: declining is always safe — the
/// fixture's untouched lowering is what keeps `Mixins.bf` verify-clean).
///
/// `body_src` is the DECLARING file's source (`srcs[def.src_file]`, mixins.md
/// §3.2) — needed to read the body's identifier spans for the free-name check.
/// In v1 (same-file gate) it equals the caller's src.
///
/// Order of checks is documented (most-specific first) but every check is a pure
/// AND, so order only affects which reason is reported, not the bool outcome.
//
// MX-T3 is the consumer. The arity-mismatch (`def.params.len() != arg_count`)
// fall-back lives in MX-T3's resolver (it picks the overload by arity before
// calling this); the predicate still re-checks it defensively.
#[allow(dead_code)]
fn mixin_expandable(
    def: &MixinDef,
    call: &MixinCallSite,
    body_src: &str,
) -> Result<(), MixinDecline> {
    // 1. Generic — def has type params, or the call supplied `Name!<T>(…)`.
    if !def.generic_params.is_empty() || call.has_type_args {
        return Err(MixinDecline::Generic);
    }
    // 2. Cross-file (v1 same-file only). Checked early: a cross-file body's spans
    //    resolve against a different src — unsupported until MX-T7.
    if def.src_file != call.caller_src_file {
        return Err(MixinDecline::CrossFile);
    }
    // 3. Const/comptime context (degrades as a non-constant init does today).
    if call.in_const_or_comptime {
        return Err(MixinDecline::ConstOrComptimeContext);
    }
    // 4. Lambda / local-fn in the body (uncollected-span `undef` hazard).
    if def.has_lambda_or_localfn {
        return Err(MixinDecline::LambdaOrLocalFn);
    }
    // 5. Lvalue-yield (`ref …` trailing) — the place-yield shape.
    if def.yields_place {
        return Err(MixinDecline::YieldsPlace);
    }
    // 6. A `..`-cascade target expression context (`Unwrap!(x)..Trim()`).
    if call.cascade {
        return Err(MixinDecline::CascadeTarget);
    }
    // 7. Param-kind / write-back gates.
    for p in &def.params {
        match p.kind {
            // `ref`/`out` params can't be bound by v1 (write-back deferred).
            MixinParamKind::ByRef | MixinParamKind::Out => {
                return Err(MixinDecline::UnsupportedParamKind);
            }
            // A `var`/by-value param is fine to BIND, but if the body assigns
            // back through it (`p = …`, `p += …`) v1 can't guarantee
            // single-assignment / write-back safety → decline. (`MixC`'s
            // `val + sA` does NOT assign `val` → not caught here; `GetVal`'s
            // `a = 123` and `AppendAndNullify`'s `str = null` ARE.)
            MixinParamKind::VarInfer | MixinParamKind::ByValue => {
                if body_assigns_param(&def.body, &p.name, body_src) {
                    return Err(MixinDecline::VarWriteBackBody);
                }
            }
        }
    }
    // 8. Arity (defensive; MX-T3's resolver matches by arity before this).
    if def.params.len() != call.arg_count {
        return Err(MixinDecline::UnsupportedParamKind);
    }
    // 9. Static-caller `this` guard: an explicit `this` while the caller is
    //    static would emit `undef(Ptr)` (§3.4).
    if !call.has_this && body_references_this(&def.body) {
        return Err(MixinDecline::ReferencesThisStatically);
    }
    // 10. Free-name guard (§3.4): a bare identifier in the body that is neither a
    //     param nor a body-local resolves in the CALLER scope. A simple v1 mixin
    //     references only its params; anything else (an owner field/static like
    //     `MixC`'s `sA`, a sibling method) is a free name v1 can't safely bind.
    if body_has_free_name(&def.body, &def.params, body_src) {
        return Err(MixinDecline::FreeNameInBody);
    }
    Ok(())
}

/// MX-T2.5 helper: whether a mixin body ASSIGNS BACK through the named param —
/// an assignment (`=`/`+=`/…) whose target's root identifier IS `param`. Used by
/// the `VarWriteBackBody` gate (mixins.md §3.8: `GetVal`'s `a = 123`,
/// `AppendAndNullify`'s `str = null`). A `var`/by-value mixin that never assigns
/// its param (only reads it, e.g. `MixC`'s `val + sA`, `Unwrap`'s `res.Value`) is
/// the "simple var-value form" §3.8 permits → not caught here. Conservative: a
/// false positive only declines (safe — falls back to the existing path).
/// (`MixA`'s `mA += addTo` assigns the OWNER FIELD `mA`, not the param `addTo`, so
/// it is caught by the FREE-NAME gate instead — both are correct DECLINEs.)
fn body_assigns_param(body: &MethodBody, param: &str, src: &str) -> bool {
    let mut writes = false;
    let check = &mut |e: &Expr| {
        if expr_assigns_name(e, param, src) {
            writes = true;
        }
    };
    match body {
        MethodBody::Expr(e) => check(e),
        MethodBody::Block(s) => for_each_stmt_expr(s, check),
        MethodBody::None => {}
    }
    writes
}

/// Whether an expression tree contains an assignment whose target's root ident is
/// `name`. Reaches statement-position assignments via `for_each_stmt_expr`; also
/// matches an assignment nested in a sub-expression.
fn expr_assigns_name(e: &Expr, name: &str, src: &str) -> bool {
    match e {
        Expr::Assign { target, value, .. } => {
            assign_target_root_is(target, name, src) || expr_assigns_name(value, name, src)
        }
        Expr::Paren { inner, .. } | Expr::Member { base: inner, .. } => {
            expr_assigns_name(inner, name, src)
        }
        Expr::Unary { operand, .. }
        | Expr::Prefix { operand, .. }
        | Expr::Cast { operand, .. }
        | Expr::PostInc { operand, .. }
        | Expr::PostDec { operand, .. } => expr_assigns_name(operand, name, src),
        Expr::Binary { lhs, rhs, .. } => {
            expr_assigns_name(lhs, name, src) || expr_assigns_name(rhs, name, src)
        }
        Expr::Ternary {
            cond, then, els, ..
        } => {
            expr_assigns_name(cond, name, src)
                || expr_assigns_name(then, name, src)
                || expr_assigns_name(els, name, src)
        }
        Expr::Call { callee, args, .. } | Expr::MixinCall { callee, args, .. } => {
            expr_assigns_name(callee, name, src) || args.iter().any(|a| expr_assigns_name(a, name, src))
        }
        Expr::Generic { base, .. } => expr_assigns_name(base, name, src),
        Expr::Index { base, args, .. } => {
            expr_assigns_name(base, name, src) || args.iter().any(|a| expr_assigns_name(a, name, src))
        }
        Expr::Initializer { base, entries, .. } => {
            expr_assigns_name(base, name, src)
                || entries.iter().any(|a| expr_assigns_name(a, name, src))
        }
        Expr::Tuple { elems, .. } => elems.iter().any(|a| expr_assigns_name(a, name, src)),
        Expr::Named { value, .. } => expr_assigns_name(value, name, src),
        _ => false,
    }
}

/// Whether an assignment target's ROOT identifier is `name` — `name`, `name += …`,
/// `name.field = …` (root `name`), `name[i] = …` (root `name`). A `this.f`/other
/// rooted target is not `name`.
fn assign_target_root_is(target: &Expr, name: &str, src: &str) -> bool {
    match target {
        Expr::Ident(s) => s.text(src) == name,
        Expr::Member { base, .. } | Expr::Index { base, .. } | Expr::Paren { inner: base, .. } => {
            assign_target_root_is(base, name, src)
        }
        _ => false,
    }
}

/// MX-T2.5 helper: whether a mixin body references `this` explicitly anywhere.
/// Used by the static-caller `this` guard (§3.4): expanding such a body where the
/// caller has no `this` (`call.has_this == false`) would emit `undef(Ptr)`.
fn body_references_this(body: &MethodBody) -> bool {
    let mut refs = false;
    let check = &mut |e: &Expr| {
        if expr_references_this(e) {
            refs = true;
        }
    };
    match body {
        MethodBody::Expr(e) => check(e),
        MethodBody::Block(s) => for_each_stmt_expr(s, check),
        MethodBody::None => {}
    }
    refs
}

/// MX-T2.5 helper: whether a mixin body references a bare identifier that is
/// neither one of `params` nor a body-local it declares — a FREE NAME v1 resolves
/// in the CALLER scope (§3.4). A simple v1 mixin (`Double(int x) => x * 2`,
/// `MixNums(int a, int b) { (a<<8)|b }`) references ONLY its params → no free
/// name → expandable. A body touching an owner field/static (`MixC`'s `sA`) or a
/// sibling symbol is declined. `body_src` reads the ident spans; `params` carry
/// the bound names. Conservative: a method-CALLEE identifier (`Foo(…)`) is NOT
/// counted as a free *value* name (calls resolve through the method namespace,
/// not the caller's locals), so an ordinary helper call doesn't over-decline;
/// only value-position bare idents and member bases count. Body-locals are
/// collected from the body's own `Stmt::Local`/`Locals` declarations.
fn body_has_free_name(body: &MethodBody, params: &[MixinParam], body_src: &str) -> bool {
    // Names bound INSIDE the body: the params, plus any local declared in a block
    // body. (An `=> expr` body declares no locals.)
    let mut bound: HashSet<String> = params.iter().map(|p| p.name.clone()).collect();
    if let MethodBody::Block(s) = body {
        collect_body_local_names(s, body_src, &mut bound);
    }
    let mut found = false;
    let check = &mut |e: &Expr| {
        if expr_has_free_name(e, &bound, body_src) {
            found = true;
        }
    };
    match body {
        MethodBody::Expr(e) => check(e),
        MethodBody::Block(s) => for_each_stmt_expr(s, check),
        MethodBody::None => {}
    }
    found
}

/// Collect the names a block body binds (its `Stmt::Local` declarations **and**
/// its case-test payload bindings), so the free-name check doesn't flag a
/// body-bound name as free. MX-T6: a `case`-test in a condition — `if (res case
/// .Err(let e))` — binds `e` into the live scope when the splice lowers the
/// condition (`case_test` calls `self.bind`), so the body's `return .Err(e)` DOES
/// resolve. The gate must treat `e` as bound (not a free name) or it would
/// wrongly DECLINE the v1 `Try!` shape. We collect those `let`/`var` payload
/// names from every condition's case-test pattern alongside the ordinary locals.
fn collect_body_local_names(stmt: &Stmt, src: &str, out: &mut HashSet<String>) {
    match stmt {
        Stmt::Local { name, .. } => {
            out.insert(name.text(src).to_string());
        }
        Stmt::Locals { decls, .. } => {
            for d in decls {
                collect_body_local_names(d, src, out);
            }
        }
        Stmt::Block { stmts, .. } => {
            for s in stmts {
                collect_body_local_names(s, src, out);
            }
        }
        Stmt::Expr { expr, .. } => collect_case_bind_names(expr, src, out),
        Stmt::If {
            cond, then, els, ..
        } => {
            collect_case_bind_names(cond, src, out);
            collect_body_local_names(then, src, out);
            if let Some(e) = els {
                collect_body_local_names(e, src, out);
            }
        }
        Stmt::While { cond, body, .. } | Stmt::DoWhile { cond, body, .. } => {
            collect_case_bind_names(cond, src, out);
            collect_body_local_names(body, src, out);
        }
        Stmt::For { body, .. } | Stmt::ForEach { body, .. } | Stmt::Defer { body, .. } => {
            collect_body_local_names(body, src, out)
        }
        _ => {}
    }
}

/// MX-T6: collect every `case`-test payload binding name in an expression tree — a
/// `Binary { op: Case, rhs }` whose pattern (`enum_pattern`) carries `let`/`var`
/// payload `Ident`s (`x case .Err(let e)` → `e`). The case-test machinery
/// (`case_test`) binds these into the live scope at lower time, so the mixin
/// free-name gate must not treat them as free. Walks the boolean structure a
/// condition can take (`&&`/`||`/`!`/parens/`not case`), since a case-test can
/// appear under those without changing that `e` is bound for the guarded branch.
fn collect_case_bind_names(e: &Expr, src: &str, out: &mut HashSet<String>) {
    match e {
        Expr::Binary {
            op: AstBin::Case,
            rhs,
            ..
        } => {
            if let Some((_, binds)) = enum_pattern(rhs, src) {
                for b in binds {
                    out.insert(b.text(src).to_string());
                }
            }
        }
        Expr::Binary { lhs, rhs, .. } => {
            collect_case_bind_names(lhs, src, out);
            collect_case_bind_names(rhs, src, out);
        }
        Expr::Unary { operand, .. } | Expr::Paren { inner: operand, .. } => {
            collect_case_bind_names(operand, src, out)
        }
        _ => {}
    }
}

/// MX-T4 empty-loop guard (mixins.md §3.6): whether a mixin body contains a
/// `break`/`continue` that targets an ENCLOSING (caller) loop — i.e. one NOT
/// nested inside a loop the body itself declares. Such an escape uses
/// `self.loops.last()` at splice time; if the caller has no enclosing loop
/// (`caller_loops_len == 0`) the existing `Stmt::Break`/`Continue` arms silently
/// no-op WITHOUT setting `terminated`, which would let the splice keep lowering
/// past a statement the program meant as a terminator (a degenerate miscompile,
/// not a panic). v1 declines such a splice up front (graceful skip → existing
/// path) so no novel IR is emitted. A `break`/`continue` INSIDE a body-declared
/// loop targets that loop (always valid) and is NOT counted.
///
/// Walks statements only (break/continue are statements `for_each_stmt_expr`
/// doesn't visit). `in_body_loop` tracks whether we are inside a loop the body
/// opened: once true, descendant break/continue belong to that loop, not the
/// caller's.
fn body_escapes_caller_loop(body: &MethodBody) -> bool {
    fn walk(s: &Stmt, in_body_loop: bool) -> bool {
        match s {
            // A bare break/continue escapes to the CALLER's loop only when not
            // already inside a loop this body opened.
            Stmt::Break { .. } | Stmt::Continue { .. } => !in_body_loop,
            // The body opens its own loop: descendants' break/continue target it.
            Stmt::While { body, .. }
            | Stmt::DoWhile { body, .. }
            | Stmt::For { body, .. }
            | Stmt::ForEach { body, .. } => walk(body, true),
            Stmt::Block { stmts, .. } => stmts.iter().any(|s| walk(s, in_body_loop)),
            Stmt::Locals { decls, .. } => decls.iter().any(|s| walk(s, in_body_loop)),
            Stmt::If { then, els, .. } => {
                walk(then, in_body_loop) || els.as_ref().is_some_and(|e| walk(e, in_body_loop))
            }
            Stmt::Defer { body, .. } => walk(body, in_body_loop),
            // A `switch` arm's `break` exits the switch, not a loop — but v1
            // gates such forms elsewhere; conservatively a top-level break/
            // continue is detected via the arms walked here. We do NOT descend
            // into a nested `Stmt::Switch` for loop-escape (its `break` is the
            // switch's), nor into a nested mixin decl. Conservative = safe.
            _ => false,
        }
    }
    match body {
        // An `=> expr` body has no statements, so no break/continue.
        MethodBody::Expr(_) | MethodBody::None => false,
        MethodBody::Block(s) => walk(s, false),
    }
}

/// Whether an expression references a bare VALUE identifier (or member base) not
/// in `bound`. A `Call`/`MixinCall` callee identifier is NOT a free value name
/// (it resolves through the method/mixin namespace), so it is skipped; the call's
/// args ARE walked. `Expr::DotIdent`/`Expr::This` are not bare value idents here.
fn expr_has_free_name(e: &Expr, bound: &HashSet<String>, src: &str) -> bool {
    match e {
        Expr::Ident(s) => !bound.contains(s.text(src)),
        // A member access `base.name`: only the BASE is a value position; `name`
        // is a member, not a caller local. The base's freeness recurses.
        Expr::Member { base, .. } => expr_has_free_name(base, bound, src),
        Expr::Paren { inner, .. } => expr_has_free_name(inner, bound, src),
        Expr::Unary { operand, .. }
        | Expr::Prefix { operand, .. }
        | Expr::Cast { operand, .. }
        | Expr::PostInc { operand, .. }
        | Expr::PostDec { operand, .. } => expr_has_free_name(operand, bound, src),
        Expr::Binary { lhs, rhs, .. } => {
            expr_has_free_name(lhs, bound, src) || expr_has_free_name(rhs, bound, src)
        }
        Expr::Assign { target, value, .. } => {
            expr_has_free_name(target, bound, src) || expr_has_free_name(value, bound, src)
        }
        Expr::Ternary {
            cond, then, els, ..
        } => {
            expr_has_free_name(cond, bound, src)
                || expr_has_free_name(then, bound, src)
                || expr_has_free_name(els, bound, src)
        }
        // The callee name resolves in the method/mixin namespace, not the
        // caller's value scope — skip it; walk the args (value positions).
        Expr::Call { args, .. } | Expr::MixinCall { args, .. } => {
            args.iter().any(|a| expr_has_free_name(a, bound, src))
        }
        Expr::Generic { base, .. } => expr_has_free_name(base, bound, src),
        Expr::Index { base, args, .. } => {
            expr_has_free_name(base, bound, src)
                || args.iter().any(|a| expr_has_free_name(a, bound, src))
        }
        Expr::Initializer { base, entries, .. } => {
            expr_has_free_name(base, bound, src)
                || entries.iter().any(|a| expr_has_free_name(a, bound, src))
        }
        Expr::Tuple { elems, .. } => elems.iter().any(|a| expr_has_free_name(a, bound, src)),
        Expr::Named { value, .. } => expr_has_free_name(value, bound, src),
        _ => false,
    }
}

/// MX-T3 gate-widening companion to [`expr_has_free_name`]: COLLECT (rather than
/// just test) every bare free VALUE name (an `Expr::Ident` or member base not in
/// `bound`) into `out`. The widened gate (mixins.md §3.4, `Lowerer::
/// all_free_names_resolve`) then checks each collected name resolves in the live
/// caller scope. Same traversal rules as `expr_has_free_name` (callee names are
/// the method/mixin namespace, not value names — skipped; args are walked).
fn collect_free_names(e: &Expr, bound: &HashSet<String>, src: &str, out: &mut Vec<String>) {
    match e {
        Expr::Ident(s) => {
            let n = s.text(src);
            if !bound.contains(n) {
                out.push(n.to_string());
            }
        }
        Expr::Member { base, .. } => collect_free_names(base, bound, src, out),
        Expr::Paren { inner, .. } => collect_free_names(inner, bound, src, out),
        Expr::Unary { operand, .. }
        | Expr::Prefix { operand, .. }
        | Expr::Cast { operand, .. }
        | Expr::PostInc { operand, .. }
        | Expr::PostDec { operand, .. } => collect_free_names(operand, bound, src, out),
        Expr::Binary { lhs, rhs, .. } => {
            collect_free_names(lhs, bound, src, out);
            collect_free_names(rhs, bound, src, out);
        }
        Expr::Assign { target, value, .. } => {
            collect_free_names(target, bound, src, out);
            collect_free_names(value, bound, src, out);
        }
        Expr::Ternary {
            cond, then, els, ..
        } => {
            collect_free_names(cond, bound, src, out);
            collect_free_names(then, bound, src, out);
            collect_free_names(els, bound, src, out);
        }
        Expr::Call { args, .. } | Expr::MixinCall { args, .. } => {
            for a in args {
                collect_free_names(a, bound, src, out);
            }
        }
        Expr::Generic { base, .. } => collect_free_names(base, bound, src, out),
        Expr::Index { base, args, .. } => {
            collect_free_names(base, bound, src, out);
            for a in args {
                collect_free_names(a, bound, src, out);
            }
        }
        Expr::Initializer { base, entries, .. } => {
            collect_free_names(base, bound, src, out);
            for a in entries {
                collect_free_names(a, bound, src, out);
            }
        }
        Expr::Tuple { elems, .. } => {
            for a in elems {
                collect_free_names(a, bound, src, out);
            }
        }
        Expr::Named { value, .. } => collect_free_names(value, bound, src, out),
        _ => {}
    }
}

/// Whether an expression tree contains an explicit `this` reference.
fn expr_references_this(e: &Expr) -> bool {
    match e {
        Expr::This(_) => true,
        Expr::Paren { inner, .. } | Expr::Member { base: inner, .. } => expr_references_this(inner),
        Expr::Unary { operand, .. }
        | Expr::Prefix { operand, .. }
        | Expr::Cast { operand, .. }
        | Expr::PostInc { operand, .. }
        | Expr::PostDec { operand, .. } => expr_references_this(operand),
        Expr::Binary { lhs, rhs, .. } => expr_references_this(lhs) || expr_references_this(rhs),
        Expr::Assign { target, value, .. } => {
            expr_references_this(target) || expr_references_this(value)
        }
        Expr::Ternary {
            cond, then, els, ..
        } => expr_references_this(cond) || expr_references_this(then) || expr_references_this(els),
        Expr::Call { callee, args, .. } | Expr::MixinCall { callee, args, .. } => {
            expr_references_this(callee) || args.iter().any(expr_references_this)
        }
        Expr::Generic { base, .. } => expr_references_this(base),
        Expr::Index { base, args, .. } => {
            expr_references_this(base) || args.iter().any(expr_references_this)
        }
        Expr::Initializer { base, entries, .. } => {
            expr_references_this(base) || entries.iter().any(expr_references_this)
        }
        Expr::Tuple { elems, .. } => elems.iter().any(expr_references_this),
        Expr::Named { value, .. } => expr_references_this(value),
        _ => false,
    }
}

/// RF-T3: the simple type name a [`TypeMeta`] records — the trailing segment of
/// the type's `defs[id].name`. A monomorph's `defs` name is already its mangled
/// form (`Box$int`); a plain class's is the simple name (`Dog`). We strip any
/// leading namespace path (`A.B.C` → `C`) so `TypeMeta.name` is the *simple*
/// name reflection.md §5.2 specifies.
fn type_meta_simple_name(full: &str) -> String {
    full.rsplit('.').next().unwrap_or(full).to_string()
}

/// RF-T3: the number of *explicit* parameters a method exposes — its ABI param
/// count minus the leading `this` carried by an instance method. Used to fill
/// [`MethodMeta::param_count`] (the reflected, source-level arity).
fn explicit_param_count(sig: &MethodSig) -> u32 {
    let n = sig.params.len();
    if sig.is_instance {
        n.saturating_sub(1) as u32
    } else {
        n as u32
    }
}

/// RF-T3: assign dense, name-sorted runtime type-ids to every reflectable type,
/// register its ClassVData (`VtableDef`) with the assigned id, and record its
/// [`TypeMeta`] into the module (reflection.md §5.2 / §4.6).
///
/// **Reflectable set** = every `StructKind::Ref` id (classes + interfaces with a
/// nominal id). This is exactly the set that already carries a `ClassVData`
/// header (RF-T2), so every emitted `VtableDef` gets a real `type_id` and the
/// registry (RF-T4) is dense over the compact reflectable id-space.
///
/// **Stability** = the ids are assigned in **mangled-name (`prefix`) order**, not
/// raw struct-id order. The prefix is unique per id (`"Dog."`, `"Box$int."`) and
/// independent of where a type lands in the corlib-prepended struct table, so a
/// newly-added corlib class shifts only the ids at/after its sort position — it
/// never renumbers an unrelated type's id arbitrarily. RF-T4/T5's registry
/// accessor indexes by this id, so the stability is load-bearing.
///
/// **Policy-gating**: `fields` is recorded only when `policy.has(FIELDS)`, and
/// `methods` only when `policy.has(METHODS)` (else left empty) — so the strip
/// policy is observable in `type_meta` (and downstream emission) without the
/// backend re-deriving it. The synthetic `$header` field (a class's offset-0
/// `ClassVData*`) is never recorded — only user-declared fields are reflected.
///
/// **CA-T3 custom attributes**: each reflectable type's RAW collected
/// `type_attr_data` (CA-T1: simple-name + folded args) is resolved + densified
/// into `TypeMeta.attributes` here — gated by the same FIELDS bit (v1 piggybacks
/// it, custom-attributes.md §3.2). Each raw attribute's `name` resolves via
/// `by_name` → `StructId` → `type_id_of` → the dense `attr_type_id`. Built-in
/// markers (no backing class), unresolved names, and value-`struct` attributes
/// (no dense id — v1 class-only) are skipped. Behavior-preserving in CA-T3:
/// populated but NOT emitted (CA-T4 emits the `%struct.AttributeInfo` table).
const ATTR_BUILTIN_MARKERS: &[&str] = &[
    // The compiler-recognized marker attributes — short-form spellings with no
    // backing class (custom-attributes.md §3.2 Seam 3 step 1). Skipping them is
    // defense-in-depth: they would already fail the `by_name` lookup below.
    "Reflect",
    "AlwaysInclude",
    "Comptime",
    "EmitGenerator",
    "Coroutine",
    "Intrinsic",
    "LinkName",
];

fn assign_type_ids_and_meta(structs: &StructTable, m: &mut Module) {
    // 1. Collect the reflectable ids (every `Ref`), then sort by mangled name
    //    (the per-id prefix) so the dense ids are deterministic and stable.
    let mut reflectable: Vec<StructId> = (0..structs.defs.len() as u32)
        .map(StructId)
        .filter(|id| matches!(structs.kinds[id.0 as usize], StructKind::Ref))
        .collect();
    reflectable.sort_by(|a, b| {
        structs.prefixes[a.0 as usize].cmp(&structs.prefixes[b.0 as usize])
    });

    // 2. The dense id map: reflectable struct id -> its name-sorted dense type-id.
    let mut type_id_of: HashMap<StructId, u32> = HashMap::with_capacity(reflectable.len());
    for (dense, id) in reflectable.iter().enumerate() {
        type_id_of.insert(*id, dense as u32);
    }

    // 3. Register each reflectable type's ClassVData with its real type-id, in
    //    DENSE id order so `m.vtables` is ordered by type-id (the registry layout
    //    RF-T4 expects), and record its `TypeMeta`.
    for id in &reflectable {
        let i = id.0 as usize;
        let type_id = type_id_of[id];
        let policy = structs.policies[i];

        // ClassVData (RF-T2's per-`Ref` header) — now with the real dense id.
        m.add_vtable(VtableDef {
            name: classvdata_name(&structs.prefixes[i]),
            entries: structs.vimpls[i].clone(),
            type_id,
        });

        // Fields — policy-gated. Skip the synthetic `$header` (offset-0
        // `ClassVData*`); record only user-declared fields, with their physical
        // field index in the struct body (the index the backend uses for the
        // GEP offset).
        let fields: Vec<FieldMeta> = if policy.has(ReflectPolicy::FIELDS) {
            structs.defs[i]
                .fields
                .iter()
                .enumerate()
                .filter(|(_, f)| f.name != "$header")
                .map(|(idx, f)| FieldMeta {
                    name: f.name.clone(),
                    ty: f.ty,
                    field_index: idx as u32,
                })
                .collect()
        } else {
            Vec::new()
        };

        // Methods — policy-gated. One `MethodMeta` per overload (each distinct
        // mangled symbol), sorted by `(name, symbol)` so the recorded order is
        // deterministic (the `methods` map iterates in unspecified order).
        let methods: Vec<MethodMeta> = if policy.has(ReflectPolicy::METHODS) {
            let mut ms: Vec<MethodMeta> = Vec::new();
            for (name, sigs) in &structs.methods[i] {
                for sig in sigs {
                    ms.push(MethodMeta {
                        name: name.clone(),
                        symbol: sig.full_name.clone(),
                        param_count: explicit_param_count(sig),
                    });
                }
            }
            ms.sort_by(|a, b| (&a.name, &a.symbol).cmp(&(&b.name, &b.symbol)));
            ms
        } else {
            Vec::new()
        };

        // Custom attributes (CA-T3) — policy-gated by the SAME FIELDS bit (v1
        // piggybacks it, custom-attributes.md §3.2). For each raw attribute
        // (CA-T1's `type_attr_data`): skip built-in markers, resolve the simple
        // name `by_name → StructId → type_id_of → dense attr_type_id`, then push
        // an `AttrMeta` carrying that dense id + the folded args. Skipped:
        //   - built-in markers (no backing class);
        //   - unresolved names (an undeclared attr / a typo — v1 tolerates,
        //     lowering has no diagnostic sink);
        //   - value-`struct` attributes (not in `type_id_of`, which only holds
        //     `StructKind::Ref` classes — the v1 class-only constraint, §1/§8).
        // Order is preserved (the source order of the brackets).
        let attributes: Vec<AttrMeta> = if policy.has(ReflectPolicy::FIELDS) {
            structs.type_attr_data[i]
                .iter()
                .filter(|raw| !ATTR_BUILTIN_MARKERS.contains(&raw.name.as_str()))
                .filter_map(|raw| {
                    let attr_struct_id = *structs.by_name.get(&raw.name)?;
                    let attr_type_id = *type_id_of.get(&attr_struct_id)?;
                    Some(AttrMeta {
                        attr_type_id,
                        args: raw.args.clone(),
                    })
                })
                .collect()
        } else {
            Vec::new()
        };

        m.add_type_meta(TypeMeta {
            type_id,
            struct_id: *id,
            name: type_meta_simple_name(&structs.defs[i].name),
            policy,
            is_ref: true,
            fields,
            methods,
            // CA-T3: the resolved + densified custom-attribute metadata. Empty
            // unless the FIELDS policy gates it in (and every raw attribute
            // resolved to a reflectable class). NOT emitted yet — CA-T4 lowers
            // this into the `%struct.AttributeInfo` table.
            attributes,
        });
    }
}
// ===========================================================================
// IT-T3: eager generator rewrite (`yield return` / `yield break` → `List<E>`)
// ===========================================================================
//
// A method is a *generator* iff its body contains a `yield return`/`yield break`
// (IT-T2's AST variants). v1 materializes the WHOLE sequence eagerly into a
// `List<E>` — no laziness, no infinite sequences (the lazy coroutine state
// machine is explicitly deferred, iterators.md §5). The generator MUST declare a
// `List<E>` return type so `E` is known syntactically (no inference).
//
// The rewrite CANNOT fabricate `Span`-backed identifiers (`__yield`, `Add`, …)
// nor mutate the borrowed-immutable AST in place (R9). The only working
// precedent is the comptime emission path (`newbf-comptime/src/emit.rs:429-432`):
// build the new code as an OWNED `String`, re-parse it with a FRESH `FileId`, and
// keep the `String` alive so the re-parsed spans stay valid. We adopt exactly
// that, at FILE granularity: for any file containing ≥1 generator, splice the
// desugar into the file's source text (a span-driven textual edit — every span
// is a byte range into the file source, token.rs:33) and re-parse the whole file.
//
// The desugar is RECURSIVE and CONTROL-FLOW-PRESERVING (R9): a `yield` inside a
// loop/if stays in situ — only the statement itself is rewritten, never its
// surrounding structure.
//   - prepend  `List<E> __yield = new List<E>();`  to the method's top-level block
//   - `yield return e;`  →  `__yield.Add(e);`   (in situ)
//   - `yield break;`     →  `return __yield;`    (in situ)
//   - append   `return __yield;`  to the method's top-level block (fall-off path)
//
// Because the re-parsed body is ordinary source, every downstream walk
// (collect_insts monomorph collection, tuple/lambda collection, ownership) only
// ever sees `new List<E>()` / `__yield.Add(e)` / `return __yield` — never a raw
// `YieldReturn`. This pass runs in `lower_program` BEFORE `StructTable::build`.

/// One textual edit: replace the byte range `[lo, hi)` of the file source with
/// `text`. An insertion is `lo == hi` (a zero-width range). Edits are collected
/// across a whole file, sorted by `lo`, and spliced in one pass (they never
/// overlap: yield-statement spans are disjoint, and the two block insertions sit
/// just inside the block braces, outside every statement span).
struct SrcEdit {
    lo: usize,
    hi: usize,
    text: String,
}

/// If `ty` is a `List<E>` path type, return its verbatim source text (e.g.
/// `List<int32>`), reused for both the `List<E> __yield` declaration and the
/// `new List<E>()` allocation. Returns `None` for any other return type — a
/// generator with a non-`List<E>` return is a v1 user error (the raw `yield`
/// then survives to the lowering diagnostic arm, never a panic).
fn generator_list_ty_text<'a>(ty: &AstType, src: &'a str) -> Option<&'a str> {
    if let AstType::Path { segments, .. } = ty
        && let Some(last) = segments.last()
        && last.name.text(src) == "List"
        && last.args.len() == 1
    {
        return Some(ty.span().text(src));
    }
    None
}

/// Recursively test whether a statement tree contains a `yield return`/`yield
/// break` (the generator predicate). Control-flow statements are descended; an
/// expression position cannot host a `yield` (it is a statement form), so no
/// expression walk is needed.
fn stmt_contains_yield(s: &Stmt) -> bool {
    match s {
        Stmt::YieldReturn { .. } | Stmt::YieldBreak { .. } => true,
        Stmt::Block { stmts, .. } | Stmt::Locals { decls: stmts, .. } => {
            stmts.iter().any(stmt_contains_yield)
        }
        Stmt::If { then, els, .. } => {
            stmt_contains_yield(then) || els.as_deref().is_some_and(stmt_contains_yield)
        }
        Stmt::While { body, .. }
        | Stmt::DoWhile { body, .. }
        | Stmt::For { body, .. }
        | Stmt::ForEach { body, .. }
        | Stmt::Defer { body, .. } => stmt_contains_yield(body),
        Stmt::Switch { arms, .. } => arms
            .iter()
            .any(|a| a.body.iter().any(stmt_contains_yield)),
        _ => false,
    }
}

/// Walk a statement tree appending one [`SrcEdit`] per `yield` statement (R9 —
/// recursive, preserving the surrounding control flow). `yield return e;` →
/// `__yield.Add(<e-text>);` (the yielded expression's verbatim source, so a
/// generic call / lambda inside it survives for the downstream collectors);
/// `yield break;` → `return __yield;`. The yield *statement's own span* is what
/// is replaced, so the enclosing loop/if is untouched.
fn collect_yield_edits(s: &Stmt, src: &str, edits: &mut Vec<SrcEdit>) {
    match s {
        Stmt::YieldReturn { span, value } => {
            let e_text = value.span().text(src);
            edits.push(SrcEdit {
                lo: span.lo as usize,
                hi: span.hi as usize,
                text: format!("__yield.Add({e_text});"),
            });
        }
        Stmt::YieldBreak { span } => {
            edits.push(SrcEdit {
                lo: span.lo as usize,
                hi: span.hi as usize,
                text: "return __yield;".to_string(),
            });
        }
        Stmt::Block { stmts, .. } | Stmt::Locals { decls: stmts, .. } => {
            for st in stmts {
                collect_yield_edits(st, src, edits);
            }
        }
        Stmt::If { then, els, .. } => {
            collect_yield_edits(then, src, edits);
            if let Some(e) = els {
                collect_yield_edits(e, src, edits);
            }
        }
        Stmt::While { body, .. }
        | Stmt::DoWhile { body, .. }
        | Stmt::For { body, .. }
        | Stmt::ForEach { body, .. }
        | Stmt::Defer { body, .. } => collect_yield_edits(body, src, edits),
        Stmt::Switch { arms, .. } => {
            for arm in arms {
                for st in &arm.body {
                    collect_yield_edits(st, src, edits);
                }
            }
        }
        // No other statement can lexically contain a `yield`.
        _ => {}
    }
}

/// Append the prologue/epilogue/yield edits for ONE generator method body to
/// `edits`. `list_ty` is the `List<E>` source text. The body is a
/// `MethodBody::Block(Stmt::Block { span, .. })`; the block span covers `{ … }`,
/// so the prologue inserts just after the opening `{` (`span.lo + 1`) and the
/// epilogue just before the closing `}` (`span.hi - 1`).
fn collect_generator_edits(body: &MethodBody, list_ty: &str, src: &str, edits: &mut Vec<SrcEdit>) {
    let MethodBody::Block(block @ Stmt::Block { .. }) = body else {
        return;
    };
    let bspan = block.span();
    let open = bspan.lo as usize + 1; // just past the `{`
    let close = bspan.hi as usize - 1; // just before the `}`
    // Prologue (top-level block only): `List<E> __yield = new List<E>();`.
    edits.push(SrcEdit {
        lo: open,
        hi: open,
        text: format!(" {list_ty} __yield = new {list_ty}(); "),
    });
    // In-situ yield rewrites, recursively (control flow preserved, R9).
    collect_yield_edits(block, src, edits);
    // Trailing fall-off return (top-level block only): the empty / no-`yield
    // break` path returns the accumulated list.
    edits.push(SrcEdit {
        lo: close,
        hi: close,
        text: " return __yield; ".to_string(),
    });
}

/// Apply a set of non-overlapping [`SrcEdit`]s to `src`, returning the rewritten
/// owned source. Edits are sorted by `lo`; an insertion (`lo == hi`) at the same
/// position as an adjacent edit keeps stable order (the two block insertions are
/// always at distinct byte offsets from every statement span).
fn apply_edits(src: &str, mut edits: Vec<SrcEdit>) -> String {
    edits.sort_by_key(|e| (e.lo, e.hi));
    let mut out = String::with_capacity(src.len() + 64);
    let mut cursor = 0usize;
    for e in edits {
        // Copy the untouched run before this edit, then the replacement.
        if e.lo >= cursor {
            out.push_str(&src[cursor..e.lo]);
            out.push_str(&e.text);
            cursor = e.hi;
        }
        // (Overlapping edits are impossible here — disjoint statement spans plus
        // the two brace-adjacent insertions — so the `else` is unreachable in
        // practice; skipping keeps us panic-free if a future caller violates it.)
    }
    out.push_str(&src[cursor..]);
    out
}

/// Walk every method/ctor/dtor body under `items`, appending generator edits for
/// each yield-bearing `List<E>`-returning method (recursing into namespaces and
/// nested types so a generator in `Outer.Inner` is reached). A yield-bearing
/// method whose return type is NOT `List<E>` is LEFT ALONE — its raw `yield`
/// flows to the lowering diagnostic arm (a user error, not a panic).
fn collect_file_generator_edits(items: &[Item], src: &str, cx: &mut GenCx, edits: &mut Vec<SrcEdit>) {
    for item in items {
        match item {
            Item::Namespace { body: Some(body), .. } => {
                collect_file_generator_edits(body, src, cx, edits);
            }
            Item::Type(td) => {
                let owner = td.name.text(src).to_string();
                collect_type_generator_edits(td, &owner, src, cx, edits)
            }
            _ => {}
        }
    }
}

/// Per-file state of the generator rewrite: the file index (for unique
/// enumerator names), a counter, and the synthesized enumerator declarations
/// to append at end of file (IL-T2a edit iii).
struct GenCx {
    file: usize,
    next: usize,
    /// N6: static-initializer methods synthesized so far in this file.
    sinit: usize,
    appended: String,
}

/// IL-T0: whether a member carries the `[Coroutine]` marker (lazy generator).
fn has_coroutine_attr(attrs: &[Attribute], src: &str) -> bool {
    attrs.iter().any(|a| attr_simple_name(a, src) == Some("Coroutine"))
}

fn collect_type_generator_edits(td: &TypeDecl, owner: &str, src: &str, cx: &mut GenCx, edits: &mut Vec<SrcEdit>) {
    let _sg = crate::scope::enter_decl(td);
    // Pre-order (an outer type's initializers before its nested types').
    collect_static_init_edit(td, owner, src, cx, edits);
    let _sg = crate::scope::enter_decl(td);
    for m in &td.members {
        match m {
            Member::Method {
                attributes,
                modifiers,
                return_ty,
                name,
                generic_params,
                params,
                constraints,
                body,
                ..
            } => {
                if let MethodBody::Block(b) = body
                    && stmt_contains_yield(b)
                    && let Some(list_ty) = generator_list_ty_text(return_ty, src)
                {
                    if has_coroutine_attr(attributes, src) {
                        // IL-T2: the lazy path. Any shape the transform does not
                        // support falls back to eager with a note on stderr.
                        let elem = match return_ty {
                            AstType::Path { segments, .. } => segments.last().map(|s| s.args[0].span().text(src)),
                            _ => None,
                        };
                        let res = if owner.contains('<') {
                            Err("a generator nested in a generic outer type".to_string())
                        } else {
                            let sname = format!("__Gen{}_{}", cx.file, cx.next);
                            let mut generic: Vec<String> =
                                td.generic_params.iter().map(|g| g.name.text(src).to_string()).collect();
                            let owner_name = if generic.is_empty() {
                                owner.to_string()
                            } else {
                                format!("{owner}<{}>", generic.join(", "))
                            };
                            generic.extend(generic_params.iter().map(|g| g.name.text(src).to_string()));
                            let mut wheres = String::new();
                            for w in td.constraints.iter().chain(constraints.iter()) {
                                let cs: Vec<&str> = w.constraints.iter().map(|c| c.span().text(src)).collect();
                                wheres.push_str(&format!(" where {} : {}", w.name.text(src), cs.join(", ")));
                            }
                            let go = crate::coroutine::GenOwner {
                                name: owner_name,
                                is_class: td.kind == TypeKind::Class,
                                members: &td.members,
                                generic,
                                wheres,
                            };
                            crate::coroutine::lower_coroutine(
                                src,
                                &go,
                                &sname,
                                elem.unwrap_or("int"),
                                params,
                                modifiers.iter().any(|(m, _)| *m == Modifier::Static),
                                body,
                            )
                        };
                        match res {
                            Ok(l) => {
                                cx.next += 1;
                                let bspan = b.span();
                                edits.push(SrcEdit {
                                    lo: bspan.lo as usize,
                                    hi: bspan.hi as usize,
                                    text: l.body,
                                });
                                let rspan = return_ty.span();
                                edits.push(SrcEdit {
                                    lo: rspan.lo as usize,
                                    hi: rspan.hi as usize,
                                    text: l.ret_ty,
                                });
                                cx.appended.push_str(&l.decl);
                                continue;
                            }
                            Err(why) => eprintln!(
                                "note: [Coroutine] generator `{owner}.{}` falls back to the eager List path: {why}",
                                name.text(src)
                            ),
                        }
                    }
                    collect_generator_edits(body, list_ty, src, edits);
                }
            }
            Member::Nested(inner) => {
                // A generic outer type is recorded in the owner text (`<…>`),
                // which makes the nested generators fall back.
                let o = if td.generic_params.is_empty() {
                    format!("{owner}.{}", inner.name.text(src))
                } else {
                    format!("{owner}<…>.{}", inner.name.text(src))
                };
                collect_type_generator_edits(inner, &o, src, cx, edits)
            }
            _ => {}
        }
    }
}

/// N7: the corlib struct behind a primitive keyword (`int32.Parse` is
/// `Int32.Parse`), as upstream names them.
fn prim_struct_name(kw: &str) -> Option<&'static str> {
    Some(match kw {
        "int8" => "Int8",
        "uint8" => "UInt8",
        "int16" => "Int16",
        "uint16" => "UInt16",
        "int32" => "Int32",
        "uint32" => "UInt32",
        "int64" | "int" | "intptr" => "Int64",
        "uint64" | "uint" | "uintptr" => "UInt64",
        "float" => "Float",
        "double" => "Double",
        "bool" => "Boolean",
        _ => return None,
    })
}

/// N6: `A.B.C` as text when `e` is a pure dotted identifier path.
fn dotted_path(e: &Expr, src: &str) -> Option<String> {
    match e {
        Expr::Ident(s) => Some(s.text(src).to_string()),
        Expr::Member { base, name, conditional: false, .. } => Some(format!("{}.{}", dotted_path(base, src)?, name.text(src))),
        _ => None,
    }
}

/// The synthesized per-type static-initializer method (N6). `lower_program`
/// calls every one, in declaration order, at the start of `Main`.
const STATIC_INIT_METHOD: &str = "__newbf_sinit";

/// Whether a static field initializer is a plain literal (already the
/// global's constant initializer — `const_field_init` — so not re-run).
fn is_literal_init(e: &Expr) -> bool {
    match e {
        Expr::Int(_) | Expr::Float(_) | Expr::Bool(_) | Expr::Char(_) | Expr::Str(_) | Expr::Null(_) => true,
        Expr::Unary { operand, .. } | Expr::Paren { inner: operand, .. } => is_literal_init(operand),
        _ => false,
    }
}

/// N6: a non-generic class/struct whose `static` fields have non-literal
/// initializers (`static int32 sX = Compute();`) gets a
/// `static void __newbf_sinit() { sX = Compute(); … }` method, in field
/// declaration order, inserted before its closing brace. The body is ordinary
/// source, so names resolve in the type's own scope.
fn collect_static_init_edit(td: &TypeDecl, owner: &str, src: &str, cx: &mut GenCx, edits: &mut Vec<SrcEdit>) {
    let _sg = crate::scope::enter_decl(td);
    // N7: generic types too — every monomorph gets its own copy of the
    // method (and of the statics it assigns), emitted only when the type is
    // instantiated; `inject_static_inits` calls each copy.
    let _ = owner;
    if !matches!(td.kind, TypeKind::Class | TypeKind::Struct) {
        return;
    }
    let mut body = String::new();
    let _sg = crate::scope::enter_decl(td);
    for m in &td.members {
        if let Member::Field { modifiers, name, init: Some(e), is_event: false, .. } = m
            && modifiers.iter().any(|(mo, _)| matches!(mo, Modifier::Static | Modifier::Const))
            && !is_literal_init(e)
        {
            let sp = e.span();
            body.push_str(&format!("{} = {}; ", name.text(src), &src[sp.lo as usize..sp.hi as usize]));
        }
    }
    let close = td.span.hi as usize;
    if body.is_empty() || close == 0 || src.as_bytes().get(close - 1) != Some(&b'}') {
        return;
    }
    // `__newbf_sinit_<file>_<seq>`: the zero-padded suffix sorts the calls
    // into declaration order (files in program order, types pre-order).
    let name = format!("{STATIC_INIT_METHOD}_{:05}_{:05}", cx.file, cx.sinit);
    cx.sinit += 1;
    edits.push(SrcEdit {
        lo: close - 1,
        hi: close - 1,
        text: format!(" public static void {name}() {{ {body}}} "),
    });
}

/// N6: run the static initializers before `Main`: prepend a call to every
/// synthesized `…__newbf_sinit` (in emission = declaration order) to the entry
/// block of each `….Main`.
fn inject_static_inits(m: &mut Module) {
    let marker = format!(".{STATIC_INIT_METHOD}_");
    let mut inits: Vec<(String, String)> = m
        .funcs
        .iter()
        .filter(|f| !f.is_extern)
        .filter_map(|f| f.name.rfind(&marker).map(|i| (f.name[i + marker.len()..].to_string(), f.name.clone())))
        .collect();
    inits.sort();
    let inits: Vec<String> = inits.into_iter().map(|(_, n)| n).collect();
    if inits.is_empty() {
        return;
    }
    for f in m.funcs.iter_mut().filter(|f| !f.is_extern && f.name.ends_with(".Main") && !f.blocks.is_empty()) {
        let mut ids = Vec::new();
        for name in &inits {
            ids.push(newbf_ir::InstId(f.insts.len() as u32));
            f.insts.push(newbf_ir::InstData {
                kind: newbf_ir::InstKind::Call { callee: newbf_ir::Callee { name: name.clone() }, args: Vec::new() },
                ty: IrType::Void,
                span: None,
            });
        }
        let entry = &mut f.blocks[0].insts;
        ids.extend(entry.drain(..));
        *entry = ids;
    }
}

/// IT-T3: for each input `(src, unit)` containing ≥1 generator, return its
/// rewritten owned source + a fresh re-parse (the comptime `emit.rs` precedent —
/// owned `String` kept alive, fresh `FileId`). The result is keyed by the input's
/// index so the caller can substitute the rewritten unit into the matching
/// `SourceFile`. An input with no generator is absent from the result (the no-op
/// fast path — non-yield code is byte-identical and untouched, so 160/160 stays
/// unchanged). The returned `(String, CompUnit)` own all their data (no borrow of
/// the inputs), so the caller can keep them alive as long as the `SourceFile`s
/// that point into them.
fn rewrite_generators(inputs: &[(&str, &CompUnit)]) -> Vec<(usize, String, CompUnit)> {
    // Fresh FileIds for re-parsed generator files, well above the prelude band
    // (10_000+) and the user band so spans never collide with an existing file.
    const GENERATOR_FILE_BASE: u32 = 50_000;
    let mut out = Vec::new();
    for (i, (src, unit)) in inputs.iter().enumerate() {
        let mut edits: Vec<SrcEdit> = Vec::new();
        let mut cx = GenCx {
            file: i,
            next: 0,
            sinit: 0,
            appended: String::new(),
        };
        collect_file_generator_edits(&unit.items, src, &mut cx, &mut edits);
        if !cx.appended.is_empty() {
            // IL-T2a edit (iii): the synthesized enumerators, appended as
            // top-level types (nested generic/struct types are member-blind).
            edits.push(SrcEdit {
                lo: src.len(),
                hi: src.len(),
                text: cx.appended,
            });
        }
        if edits.is_empty() {
            continue; // no generator in this input — leave it untouched.
        }
        let new_src = apply_edits(src, edits);
        let fid = FileId(GENERATOR_FILE_BASE + i as u32);
        let (new_unit, _pdiags) = parse_file(&new_src, fid);
        // A parse error in the desugared source would surface downstream as an
        // ordinary diagnostic; the rewrite only inserts well-formed `List<E>`
        // statements, so this is not expected. Keep the (owned) source + unit.
        out.push((i, new_src, new_unit));
    }
    out
}

pub fn lower_program(files: &[SourceFile<'_>], _program: &Program) -> Module {
    LOWER_DIAGS.with(|d| d.borrow_mut().clear());
    // Prepend the corlib prelude as source — parsed, then composed at the AST
    // and lowered once with the user program (STDLIB.md). The prelude units are
    // owned here for the duration of lowering.
    let prelude = newbf_corlib::prelude();
    let prelude_units: Vec<CompUnit> = prelude
        .iter()
        .enumerate()
        .map(|(i, ns)| parse_file(ns.1, FileId(10_000u32 + i as u32)).0)
        .collect();

    // IT-T3: rewrite every yield-bearing `List<E>`-returning generator into an
    // eager `List<E>`-building method BEFORE `StructTable::build`/`collect_insts`
    // (so every downstream walk sees only `new List<E>()` / `__yield.Add(e)`,
    // never a raw `YieldReturn`). The inputs mirror `all`'s order — prelude units
    // first, then the user files — so a rewrite's index maps back to its slot. The
    // owned `(String, CompUnit)` results are kept alive in `gen_rewrites` for the
    // whole function, so the substituted `SourceFile`s' spans stay valid (R9, the
    // comptime `emit.rs:429-432` precedent). Empty (the fast path) for every
    // generator-free program — non-yield code is untouched, so 160/160 + the
    // existing run-corpus are byte-identical.
    let gen_inputs: Vec<(&str, &CompUnit)> = prelude_units
        .iter()
        .enumerate()
        .map(|(i, unit)| (prelude[i].1, unit))
        .chain(files.iter().map(|f| (f.src, f.unit)))
        .collect();
    let gen_rewrites = rewrite_generators(&gen_inputs);
    // Index → position in `gen_rewrites`, so the `all`-build below can substitute
    // the rewritten unit/source in place of the original.
    let rewrite_at: HashMap<usize, usize> = gen_rewrites
        .iter()
        .enumerate()
        .map(|(k, (idx, _, _))| (*idx, k))
        .collect();

    let prelude_count = prelude_units.len();
    let mut all: Vec<SourceFile> = prelude_units
        .iter()
        .enumerate()
        .map(|(i, unit)| {
            // Substitute the rewritten (src, unit) for a generator-bearing prelude
            // unit; otherwise the original. (The corlib has no generators today,
            // so this is the identity in practice — but kept general.)
            let (src, unit): (&str, &CompUnit) = match rewrite_at.get(&i) {
                Some(&k) => (gen_rewrites[k].1.as_str(), &gen_rewrites[k].2),
                None => (prelude[i].1, unit),
            };
            SourceFile {
                file: FileId(10_000u32 + i as u32),
                src,
                unit,
                // Corlib prelude units carry a synthetic name (their allocations
                // are library code, not user `new`s; named-leak reporting ignores
                // them).
                name: prelude[i].0,
            }
        })
        .collect();
    for (j, f) in files.iter().enumerate() {
        let idx = prelude_count + j;
        // Substitute the rewritten (src, unit) for a generator-bearing user file.
        let (src, unit): (&str, &CompUnit) = match rewrite_at.get(&idx) {
            Some(&k) => (gen_rewrites[k].1.as_str(), &gen_rewrites[k].2),
            None => (f.src, f.unit),
        };
        all.push(SourceFile {
            file: f.file,
            src,
            unit,
            name: f.name,
        });
    }

    let mut m = Module::new("program");
    let mut structs = StructTable::build(&all);
    // Collect anonymous lambdas (paramless, target-typed) before lowering: each
    // gets a `$lambdaN` symbol recorded by span (so `Expr::Lambda` lowers to its
    // address) and its body is queued to emit as a free function below.
    let mut local_fn_emits: Vec<LocalFnEmit> = Vec::new();
    for f in &all {
        collect_local_fns(&f.unit.items, f.src, &mut structs, &mut local_fn_emits);
    }
    let mut lambda_emits: Vec<LambdaEmit> = Vec::new();
    // FV-T6a: inline-arg lambdas collected separately — their param TYPES are
    // unknown here (they come from the resolved callee sig during lowering), so
    // each carries only its symbol + param-name spans + body; the emit pass
    // below fills in the types from `structs.inline_lambda_sigs`.
    let mut inline_lambda_emits: Vec<InlineLambdaEmit> = Vec::new();
    for f in &all {
        collect_lambdas(
            &f.unit.items,
            f.src,
            &mut structs,
            &mut lambda_emits,
            &mut inline_lambda_emits,
        );
    }
    m.structs = structs.defs.clone();
    // RF-T3: assign each reflectable type a dense, **name-sorted** runtime
    // type-id, then register its ClassVData (with the real id) and record its
    // reflection metadata. Reflectable = every `StructKind::Ref` id (the set that
    // already gets a ClassVData header — RF-T2); name-sort makes the ids stable
    // across corlib growth (a new corlib class doesn't renumber unrelated types
    // arbitrarily). The dense id is what goes into both `VtableDef.type_id` (the
    // `i32 mType` word) and `TypeMeta.type_id`. Behavior-preserving for RF-T3:
    // nothing reads `mType`/`type_meta` yet (RF-T4/T5 wire them), so only the
    // emitted ClassVData constant changes from 0 to the dense id.
    assign_type_ids_and_meta(&structs, &mut m);
    // Emit a mutable module global for each `static` field.
    for (sym, ty) in &structs.statics {
        m.add_global(GlobalDef {
            name: sym.clone(),
            ty: *ty,
            init: structs.static_inits.get(sym).cloned(),
        });
    }
    for f in &all {
        lower_items(&f.unit.items, "", f.src, f.name, &structs, &mut m);
    }
    // CMV2-T1.5: a `[Comptime]` method is compile-time-only (stripped from the
    // final program), so it is not part of its type's reflected method set —
    // neither in the comptime sandbox nor at runtime. `m.comptime` is filled
    // while lowering the bodies above, after `assign_type_ids_and_meta` built
    // the metadata, so the filter runs here.
    if !m.comptime.is_empty() {
        let ct: HashSet<String> = m.comptime.iter().cloned().collect();
        for tm in &mut m.type_meta {
            tm.methods.retain(|mm| !ct.contains(&mm.symbol));
        }
    }
    // Emit each collected lambda as a free function `$lambdaN() -> R { body }`.
    // An expression body (`=> e`) returns `e`; a block body lowers as-is.
    for (name, ret, params, body, lsrc) in &lambda_emits {
        let mb = match *body {
            Stmt::Expr { expr, .. } => MethodBody::Expr(expr.clone()),
            other => MethodBody::Block(other.clone()),
        };
        let caps = structs
            .lambda_captures
            .borrow()
            .get(name)
            .cloned()
            .unwrap_or_default();
        // FV-T2: route *every* lambda through `emit_closure` so each `$lambdaN`
        // is uniformly `$self`-leading (param 0 = `$self: Ptr`). A non-capturing
        // body gets an empty `caps` list and simply ignores `$self` (the uniform
        // call passes a `null` target). This is the one callee ABI behind the
        // single uniform calling convention (`code(target, args…)`).
        if let Some(func) =
            emit_closure(name, *ret, params, &caps, &mb, lsrc, &structs, &mut m.alloc_sites)
        {
            m.add_function(func);
        }
    }
    // FV-T6b: emit each INLINE-arg lambda. Its `(ret, ptys)` were recorded by the
    // call site into `inline_lambda_sigs` when the callee param was resolved; zip
    // those param types with the lambda's param NAME spans to build the `(name,
    // ty)` pairs, then emit through the SAME `emit_closure` path as a declared
    // lambda (so captures and the `$self`-leading ABI are identical). An inline
    // lambda that was never reached as a typed call arg has no recorded sig — it
    // emits paramless (a degenerate but well-typed body; it is never called).
    let inline_sigs = structs.inline_lambda_sigs.borrow().clone();
    for (name, pspans, body, lsrc) in &inline_lambda_emits {
        let mb = match *body {
            Stmt::Expr { expr, .. } => MethodBody::Expr(expr.clone()),
            other => MethodBody::Block(other.clone()),
        };
        let (ret, ptys) = inline_sigs.get(name).cloned().unwrap_or((IrType::Void, vec![]));
        // Pair each lambda param name with the resolved callee param type. If the
        // arity disagrees (a malformed call), zip stops at the shorter — the call
        // site won't have produced a usable value either way.
        let param_pairs: Vec<(String, IrType)> = pspans
            .iter()
            .zip(ptys.iter())
            .map(|(nspan, t)| (nspan.text(lsrc).to_string(), *t))
            .collect();
        let caps = structs
            .lambda_captures
            .borrow()
            .get(name)
            .cloned()
            .unwrap_or_default();
        if structs.method_ref_lambdas.borrow().contains(name.as_str()) {
            continue;
        }
        if let Some(func) = emit_closure(
            name,
            ret,
            &param_pairs,
            &caps,
            &mb,
            lsrc,
            &structs,
            &mut m.alloc_sites,
        ) {
            m.add_function(func);
        }
    }
    // Emit each local (nested) function as a plain free function under its
    // `$localfn{N}` symbol. Non-capturing: the body lowers like a static method
    // with its own params (no access to the enclosing method's locals).
    for (sym, ret, params, body, lsrc, rsig) in &local_fn_emits {
        let mb = MethodBody::Block((*body).clone());
        let empty: HashMap<String, Vec<MethodSig>> = HashMap::new();
        let caps = structs.local_fn_caps.borrow().get(sym).cloned().unwrap_or_default();
        let lname = structs
            .local_fn_syms
            .iter()
            .find(|(_, v)| *v == sym)
            .map(|(k, _)| k.text(lsrc).to_string())
            .unwrap_or_default();
        let ptys: Vec<IrType> = params.iter().map(|p| param_ir_ty(p, lsrc, &structs, &[])).collect();
        LOCALFN_SETUP.with(|c| *c.borrow_mut() = Some((lname, sym.clone(), *ret, ptys, caps)));
        if let Some(func) = lower_method(
            sym.clone(),
            *ret,
            params,
            &mb,
            lsrc,
            &empty,
            &structs,
            None,
            &[],
            &[],
            None,
            rsig.clone(),
            None, // N8: the declared return type (an int-backed enum target-types `.Case`)
            None, // CB-T3: not an emit generator (generic-method monomorph).
            "",   // MS-T7: local fns are collected across files; name unknown.
            &mut m.alloc_sites,
        ) {
            m.add_function(func);
        }
    }
    // Lower each monomorphized instantiation's methods/ctors at its mono id and
    // mangled prefix, with its type-parameter env (so a `T` resolves concretely).
    let mut generics: GenericDecls = HashMap::new();
    for f in &all {
        index_generic_decls(&f.unit.items, f.src, &mut generics);
    }
    for (id, name, env) in &structs.monos {
        // MX-T5: re-find the decl by (name, arity) — the mono's env length is its
        // arity — so a `Result<int32>` mono emits `Result<T>`'s methods, not
        // `Result<T, E>`'s.
        if let Some(&(decl, decl_src)) = generics.get(&(name.clone(), env.len())) {
            let prefix = structs.prefixes[id.0 as usize].clone();
            // MS-T7: a type monomorph's source file is the template's file; we
            // don't thread the per-mono file name here, so name sites `""`.
            lower_type_at(decl, Some(*id), &prefix, env, decl_src, "", &structs, &mut m);
        }
    }
    // Emit each generic-*method* monomorph: re-find its decl via `(owner, name)`
    // and lower its body with the instantiation's type-param env, so a `T`
    // resolves concretely. A `None`-owner / static monomorph is a receiver-less
    // free function; a `Some(owner)` *instance* monomorph (GM-A3b) is emitted as
    // a real instance method — `this_ty = Ref(owner)` (so `lower_method` spills a
    // leading `this` and `this.field` / bare sibling calls in the body resolve)
    // and the owner's method table is its `sigs`.
    let mut gmethods: GenMethodDecls = HashMap::new();
    for f in &all {
        index_generic_methods(&f.unit.items, f.src, &structs, &mut gmethods);
    }
    // GM-B1: index each type monomorph's generic methods under
    // `(Some(mono_id), name)` (from the template decl) so a generic-method
    // monomorph on a generic owner (`List<int32>.Map<R>`) re-finds its decl
    // below. Mirrors the same augmentation in `StructTable::build` (step 4c-bis).
    index_gmethods_on_monos(&structs.monos, &generics, &mut gmethods);
    let empty: HashMap<String, Vec<MethodSig>> = HashMap::new();
    for mono in &structs.gen_method_monos {
        // The number of the method's OWN type-parameters: the monomorph's `env`
        // is `owner-mono bindings ++ method bindings` (GM-B1), so for an owner
        // that is itself a type monomorph the leading entries are the owner's
        // `T…` and must be excluded when matching the decl's `generic_params`.
        let owner_tparams = match mono.owner {
            Some(oid) => structs
                .monos
                .iter()
                .find(|(id, _, _)| *id == oid)
                .map(|(_, _, e)| e.len())
                .unwrap_or(0),
            None => 0,
        };
        let method_tparams = mono.env.len() - owner_tparams;
        // Re-find the decl via `(owner, name)`, picking the overload whose
        // type-param arity matches the method's OWN type-params (mirrors the
        // collector's overload selection, combined-env aware).
        if let Some(&(member, mdecl_src)) = gmethods.get(&(mono.owner, mono.name.clone())).and_then(
            |v| {
                v.iter().find(|(m, _)| {
                    matches!(m, Member::Method { generic_params, .. }
                        if generic_params.len() == method_tparams)
                })
            },
        ) && let Member::Method {
            return_ty,
            params,
            body,
            modifiers,
            ..
        } = member
        {
            // FV-T3: keep the emitted return type in lockstep with the recorded
            // generic-method sig (`record_method_inst` uses `lower_value_ty`), so
            // a `function`-returning generic method's ret is `$Func` on both sides.
            let ret = lower_value_ty(return_ty, mdecl_src, &structs, &mono.env);
            // Instance monomorph iff non-static AND owned by a concrete type —
            // identical to `record_method_inst`'s `is_instance` rule so the ABI
            // (leading `this`) agrees between sig, call site, and definition.
            let is_static = modifiers
                .iter()
                .any(|(mo, _)| matches!(mo, Modifier::Static));
            let this_ty = match mono.owner {
                Some(oid) if !is_static => Some(IrType::Ref(oid)),
                _ => None,
            };
            // For an instance monomorph, resolve `this.field` / bare sibling calls
            // through the owner's method table; otherwise no sibling scope.
            let sigs: &HashMap<String, Vec<MethodSig>> = match (this_ty, mono.owner) {
                (Some(_), Some(oid)) => &structs.methods[oid.0 as usize],
                _ => &empty,
            };
            if let Some(func) = lower_method(
                mono.sym.clone(),
                ret,
                params,
                body,
                mdecl_src,
                sigs,
                &structs,
                this_ty,
                &mono.env,
                &[],
                mono.owner,
                ret_fn_sig_of_ty(return_ty, mdecl_src, &structs, &mono.env),
                Some(return_ty), // N8: the declared return type (an int-backed enum target-types `.Case`)
                None, // CB-T3: not an emit generator (generic-method monomorph).
                "",   // MS-T7: generic-method monomorphs are file-agnostic.
                &mut m.alloc_sites,
            ) {
                m.add_function(func);
            }
        }
    }
    // FV-T4: emit each collected static method-ref thunk once. This runs LAST so
    // every reference site (regular method bodies, lambda/local-fn bodies, and
    // generic monomorph bodies above) has already populated the de-dup set.
    let thunks: Vec<MethodRefThunk> = structs
        .method_ref_thunks
        .borrow()
        .values()
        .cloned()
        .collect();
    for thunk in &thunks {
        m.add_function(emit_method_ref_thunk(thunk));
    }
    // N4: one `{prefix}$destroy` thunk per class with a destructor anywhere in
    // its chain; the backend stores it in the class's ClassVData `mDestroy`.
    emit_destroy_thunks(&structs, &mut m);
    // N4/DE-T0: the hand-emitted `Multicast` verbs (16-byte `$Func` stride).
    emit_multicast_fns(&structs, &mut m);
    // N4: move the lowering diagnostics (unresolved bare names) into the module.
    m.diagnostics = LOWER_DIAGS.with(|d| std::mem::take(&mut *d.borrow_mut()));
    m.diagnostics.dedup();
    inject_static_inits(&mut m);
    // N10: an `undef` that reaches a value is a compile error, not a value
    // that happens to read right on one target. Only when lowering raised no
    // diagnostic of its own: error recovery after a diagnostic yields undef.
    if m.diagnostics.is_empty() {
        lint_undefs(&all, &mut m);
    }
    m
}

/// N10: one diagnostic per reachable `undef` use, naming the function and
/// (when the statement span is known) `file:line`.
fn lint_undefs(all: &[SourceFile], m: &mut Module) {
    let mut seen = HashSet::new();
    for f in &m.funcs {
        for u in newbf_ir::undef_uses(f) {
            let at = u.span.and_then(|sp| {
                all.iter().find(|sf| sf.file == sp.file).map(|sf| {
                    let line = sf.src.get(..sp.lo as usize).map_or(0, |p| p.matches('\n').count() + 1);
                    format!("{}:{line}", if sf.name.is_empty() { "<input>" } else { sf.name })
                })
            });
            let msg = format!(
                "{}: error: undefined value reaches code: {} (in `{}`)",
                at.unwrap_or_else(|| "<unknown>".into()),
                u.what,
                u.func
            );
            if seen.insert(msg.clone()) {
                m.diagnostics.push(msg);
            }
        }
    }
}

/// Emit a method-ref thunk `<sym>($self, P…) -> ret` absorbing the uniform
/// convention's hidden `$self` (param 0) so a method (which has either no `$self`
/// or a `this`-typed leading param) is callable through the same `code(target,
/// args…)` shape as a lambda/closure.
///   - **static** (FV-T4): ignore `$self` and tail-call `<full>(P…)`.
///   - **bound** (FV-T5): forward `$self` as the receiver `this` and tail-call
///     `<full>($self, P…)`. The receiver is a class body `Ptr` (target); in the
///     opaque-pointer IR it is ABI-identical to the method's `Ref(owner)` `this`
///     param, so the `((T)$self)` cast is implicit (no IR cast needed).
/// The deduplicated destructor chain of a concrete class: derived first, root
/// last (inheritance composes a base dtor into a derived that declares none,
/// so one symbol can repeat down the chain).
fn dtor_chain(structs: &StructTable, id: StructId) -> Vec<String> {
    // N12: every `$dtor` ends by running its field destructors and then its
    // base's destructor (`dtor_exit_calls`), as upstream does, so only the
    // most-derived one is called here.
    structs.dtor_of(id).into_iter().collect()
}

/// N12: what a destructor of type `id` runs at each exit, before its
/// method-scope `defer::`/`scope::` cleanup (upstream's order): its own field
/// destructors in reverse declaration order, then the base class's
/// destructor. `fdtors` are the field-destructor symbols in declaration order.
fn dtor_exit_calls(structs: &StructTable, id: StructId, fdtors: &[String]) -> Vec<String> {
    let mut v: Vec<String> = fdtors.iter().rev().cloned().collect();
    let own = structs.dtor_of(id);
    if let Some(b) = structs.bases[id.0 as usize]
        && let Some(bd) = structs.dtor_of(b)
        && Some(&bd) != own.as_ref()
    {
        v.push(bd);
    }
    v
}

/// N13: whether a parameter type of a `function`/`delegate` type was written
/// `ref T` / `out T`. The parser keeps only the type, so read the source.
fn is_ref_fn_param(t: &AstType, src: &str) -> bool {
    let Some(before) = src.get(..t.span().lo as usize) else { return false };
    let b = before.trim_end();
    (b.ends_with("ref") || b.ends_with("out"))
        && !b[..b.len() - 3].ends_with(|c: char| c.is_alphanumeric() || c == '_')
}

/// N13: a `function`/`delegate` parameter's IR type: the address for a
/// `ref`/`out` param, else its value type.
fn fn_param_ty(t: &AstType, src: &str, structs: &StructTable, env: TyEnv) -> IrType {
    if is_ref_fn_param(t, src) { IrType::Ptr } else { lower_value_ty(t, src, structs, env) }
}

/// N13: a side-effect-free name path: `a`, `this`, `a.b.c`.
fn is_plain_path(e: &Expr) -> bool {
    match e {
        Expr::Ident(_) | Expr::This(_) => true,
        Expr::Member { base, conditional: false, .. } => is_plain_path(base),
        Expr::Paren { inner, .. } => is_plain_path(inner),
        _ => false,
    }
}

/// N13: whether `T?` of this IR type is a `Nullable<T>` (a value type).
fn nullable_wraps(t: IrType) -> bool {
    !matches!(t, IrType::Ptr | IrType::Ref(_) | IrType::Void)
}

/// N13: the `Nullable<T>` monomorph for `T`, when one was collected.
fn nullable_struct(structs: &StructTable, t: IrType) -> Option<StructId> {
    if !nullable_wraps(t) {
        return None;
    }
    structs.by_name.get(&mangle_generic("Nullable", &[t])).copied()
}

/// N13: `T` when `t` is a `Nullable<T>` value.
fn nullable_inner(structs: &StructTable, t: IrType) -> Option<IrType> {
    let IrType::Struct(id) = t else { return None };
    let def = &structs.defs[id.0 as usize];
    if def.name.starts_with("Nullable$") && def.fields.len() == 2 {
        Some(def.fields[0].ty)
    } else {
        None
    }
}

/// N13: whether the lambda at `span` has a capture clause with `&`
/// (`[&] (a) => …`). The parser drops the clause, so read it from the source.
fn lambda_captures_by_ref(span: Span, src: &str) -> bool {
    let Some(before) = src.get(..span.lo as usize) else { return false };
    let before = before.trim_end();
    if !before.ends_with(']') {
        return false;
    }
    let Some(open) = before.rfind('[') else { return false };
    before[open..].contains('&')
}

/// N13: the lambda under parentheses and a `new`/`scope` allocation.
fn lambda_core(mut e: &Expr) -> &Expr {
    loop {
        match e {
            Expr::Paren { inner, .. } => e = inner,
            Expr::Prefix {
                kw: PrefixKw::New | PrefixKw::Scope,
                operand,
                ..
            } => e = operand,
            _ => return e,
        }
    }
}

/// N12: the diagnostic for a bare call `name(…)` that resolves to nothing.
fn unknown_call_msg(name: &str, has_overloads: bool) -> String {
    if has_overloads {
        format!("no overload of `{name}` matches these arguments")
    } else {
        format!("the name `{name}` does not exist in the current context (an outside symbol needs an `extern` with `[LinkName]`)")
    }
}

const I32: IrType = IrType::Int { bits: 32, signed: true };

/// N12: whether a constructor declaration is an initializer block
/// `this { … }` (no parameter list), which runs before every constructor.
fn is_init_block(span: Span, src: &str) -> bool {
    let text = span.text(src);
    let Some(i) = text.find("this") else { return false };
    text[i + 4..].trim_start().starts_with('{')
}

thread_local! {
    /// N14: set while lowering a local function: its own name, symbol, ret,
    /// param types and captures. `lower_method` then takes a leading `$env`
    /// param and binds each capture to the address stored in it.
    static LOCALFN_SETUP: std::cell::RefCell<Option<(String, String, IrType, Vec<IrType>, Vec<(String, IrType)>)>> = const { std::cell::RefCell::new(None) };
}

thread_local! {
    /// N12: the next `lower_method` lowers a `mut` enum method.
    static MUT_THIS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

thread_local! {
    /// N12: set just before `lower_method` lowers a destructor or a field
    /// destructor, taken by it: the calls (on `this`) to run at every exit
    /// of the body, and the field `_` names (index in the layout).
    static DTOR_SETUP: std::cell::RefCell<Option<(Vec<String>, Option<u32>)>> = const { std::cell::RefCell::new(None) };
}

/// N4 (R-DE4): whether a value of type `ty` held in a field needs destroying:
/// the corlib `Multicast` (an event's buffer), a value struct with its own
/// `~this()`, or a value struct holding such a field.
fn field_needs_destroy(structs: &StructTable, ty: IrType, depth: u32) -> bool {
    let IrType::Struct(sid) = ty else {
        return false;
    };
    if depth > 8 || sid == structs.func_struct {
        return false;
    }
    if multicast_layout(structs).is_some_and(|(mid, _)| mid == sid) || structs.dtor_of(sid).is_some() {
        return true;
    }
    structs.defs[sid.0 as usize]
        .fields
        .iter()
        .any(|f| field_needs_destroy(structs, f.ty, depth + 1))
}

/// N4 (R-DE4): destroy the value-struct fields of the object/struct at `obj`
/// (type `id`), in reverse declaration order: a value struct's own `~this()`
/// first, then its fields; a `Multicast` (an event) is `Multicast.Dispose`d.
/// Runs AFTER the owner's destructor chain (members outlive the dtor body).
fn emit_field_dtors(fb: &mut FunctionBuilder, structs: &StructTable, obj: Value, id: StructId, depth: u32) {
    if depth > 8 {
        return;
    }
    let mid = multicast_layout(structs).map(|(m, _)| m);
    let fields: Vec<(u32, StructId)> = structs.defs[id.0 as usize]
        .fields
        .iter()
        .enumerate()
        .filter(|(_, f)| field_needs_destroy(structs, f.ty, depth))
        .filter_map(|(i, f)| match f.ty {
            IrType::Struct(sid) => Some((i as u32, sid)),
            _ => None,
        })
        .collect();
    for (idx, sid) in fields.into_iter().rev() {
        let fp = fb.field_addr(obj.clone(), id, idx);
        if Some(sid) == mid {
            fb.call("Multicast.Dispose", vec![fp], IrType::Void);
            continue;
        }
        if let Some(d) = structs.dtor_of(sid) {
            fb.call(d, vec![fp.clone()], IrType::Void);
        }
        emit_field_dtors(fb, structs, fp, sid, depth + 1);
    }
}

/// Whether a class's layout holds a field that needs destroying (R-DE4).
fn has_field_dtors(structs: &StructTable, id: StructId) -> bool {
    structs.defs[id.0 as usize]
        .fields
        .iter()
        .any(|f| field_needs_destroy(structs, f.ty, 0))
}

/// N4: emit `void {prefix}$destroy(ptr obj)` — the class's whole destructor
/// chain, no free — for every class (`StructKind::Ref`) whose chain is
/// non-empty and fully emitted. The backend points ClassVData `mDestroy` at it
/// (null for a class without one), so `delete` through an interface or a base
/// reference runs the object's REAL destructors.
fn emit_destroy_thunks(structs: &StructTable, m: &mut Module) {
    let emitted: HashSet<String> = m.funcs.iter().map(|f| f.name.clone()).collect();
    for i in 0..structs.defs.len() {
        if !matches!(structs.kinds[i], StructKind::Ref) {
            continue;
        }
        let id = StructId(i as u32);
        let chain = dtor_chain(structs, id);
        let fields = has_field_dtors(structs, id);
        if (chain.is_empty() && !fields) || !chain.iter().all(|d| emitted.contains(d)) {
            continue;
        }
        let name = format!("{}$destroy", structs.prefixes[i]);
        if emitted.contains(&name) {
            continue;
        }
        let params = vec![IrParam {
            name: Some("obj".to_string()),
            ty: IrType::Ptr,
        }];
        let mut fb = FunctionBuilder::new(name, params, IrType::Void);
        for d in chain {
            fb.call(d, vec![Value::Param(0)], IrType::Void);
        }
        emit_field_dtors(&mut fb, structs, Value::Param(0), id, 0);
        fb.ret(None);
        m.add_function(fb.finish());
    }
}

/// N4/DE-T0: `Multicast`'s id and its `(mItems, mCount, mCap)` field indices.
fn multicast_layout(structs: &StructTable) -> Option<(StructId, [u32; 3])> {
    let id = *structs.by_name.get("Multicast")?;
    let f = &structs.defs[id.0 as usize].fields;
    let at = |n: &str| f.iter().position(|x| x.name == n).map(|i| i as u32);
    Some((id, [at("mItems")?, at("mCount")?, at("mCap")?]))
}

/// N4/DE-T0: hand-emit `Multicast.Add(this*, $Func)`, `Multicast.Remove(this*,
/// $Func)` and `Multicast.Dispose(this*)` (delegates-events.md §3.3). The
/// buffer holds `$Func` values: it is sized by `size_of($Func)` and EVERY
/// element address uses the explicit `Struct(func_struct)` element type, so the
/// stride is 16 bytes (R-DE2). `this` is always the event's address.
fn emit_multicast_fns(structs: &StructTable, m: &mut Module) {
    let Some((mid, [fi, fc, fcap])) = multicast_layout(structs) else {
        return;
    };
    let fid = structs.func_struct;
    let func = IrType::Struct(fid);
    let i64t = IrType::I64;
    let null = || Value::Const(Const::Null);
    let int = |v: i128| Value::int(v, IrType::I64);
    let this_param = || IrParam {
        name: Some("this".to_string()),
        ty: IrType::Ptr,
    };
    let f_param = || IrParam {
        name: Some("f".to_string()),
        ty: func,
    };

    // ── Add: grow when full (cap 0 → 4, else ×2; copy; free old), append. ──
    let mut fb = FunctionBuilder::new("Multicast.Add", vec![this_param(), f_param()], IrType::Void);
    let this = Value::Param(0);
    let (pi, pc, pcap) = (
        fb.field_addr(this.clone(), mid, fi),
        fb.field_addr(this.clone(), mid, fc),
        fb.field_addr(this.clone(), mid, fcap),
    );
    let count = fb.load(pc.clone(), i64t);
    let cap = fb.load(pcap.clone(), i64t);
    let full = fb.cmp(CmpPred::Sge, count.clone(), cap.clone());
    let grow_b = fb.create_block("mc.grow");
    let copy_head = fb.create_block("mc.copy.head");
    let copy_body = fb.create_block("mc.copy.body");
    let copy_done = fb.create_block("mc.copy.done");
    let free_b = fb.create_block("mc.free");
    let swap_b = fb.create_block("mc.swap");
    let append_b = fb.create_block("mc.append");
    fb.cond_br(full, grow_b, append_b);
    fb.switch_to(grow_b);
    let is_zero = fb.cmp(CmpPred::Eq, cap.clone(), int(0));
    let dbl = fb.bin(IrBin::Mul, cap, int(2), i64t);
    let ncap = fb.select(is_zero, int(4), dbl, i64t);
    let esz = fb.size_of(fid);
    let bytes = fb.bin(IrBin::Mul, ncap.clone(), esz, i64t);
    let nbuf = fb.call(
        "newbf_alloc",
        vec![bytes, Value::int(-1, IrType::I32), Value::int(0, IrType::I32)],
        IrType::Ptr,
    );
    let old = fb.load(pi.clone(), IrType::Ptr);
    let j = fb.alloca(i64t);
    fb.store(j.clone(), int(0));
    fb.br(copy_head);
    fb.switch_to(copy_head);
    let jv = fb.load(j.clone(), i64t);
    let more = fb.cmp(CmpPred::Slt, jv.clone(), count.clone());
    fb.cond_br(more, copy_body, copy_done);
    fb.switch_to(copy_body);
    let from = fb.elem_addr(old.clone(), func, jv.clone());
    let to = fb.elem_addr(nbuf.clone(), func, jv.clone());
    let e = fb.load(from, func);
    fb.store(to, e);
    let jn = fb.bin(IrBin::Add, jv, int(1), i64t);
    fb.store(j, jn);
    fb.br(copy_head);
    fb.switch_to(copy_done);
    let had = fb.cmp(CmpPred::Ne, old.clone(), null());
    fb.cond_br(had, free_b, swap_b);
    fb.switch_to(free_b);
    fb.call("newbf_free", vec![old], IrType::Void);
    fb.br(swap_b);
    fb.switch_to(swap_b);
    fb.store(pi.clone(), nbuf);
    fb.store(pcap, ncap);
    fb.br(append_b);
    fb.switch_to(append_b);
    let items = fb.load(pi, IrType::Ptr);
    let slot = fb.elem_addr(items, func, count.clone());
    fb.store(slot, Value::Param(1));
    let c1 = fb.bin(IrBin::Add, count, int(1), i64t);
    fb.store(pc, c1);
    fb.ret(None);
    m.add_function(fb.finish());

    // ── Remove: the FIRST entry whose code AND target equal f's; shift down. ──
    let mut fb = FunctionBuilder::new("Multicast.Remove", vec![this_param(), f_param()], IrType::Void);
    let this = Value::Param(0);
    let fslot = fb.alloca(func);
    fb.store(fslot.clone(), Value::Param(1));
    let fca = fb.field_addr(fslot.clone(), fid, 0);
    let fcode = fb.load(fca, IrType::Ptr);
    let fta = fb.field_addr(fslot, fid, 1);
    let ftarget = fb.load(fta, IrType::Ptr);
    let pi = fb.field_addr(this.clone(), mid, fi);
    let pc = fb.field_addr(this, mid, fc);
    let items = fb.load(pi, IrType::Ptr);
    let count = fb.load(pc.clone(), i64t);
    let j = fb.alloca(i64t);
    fb.store(j.clone(), int(0));
    let head = fb.create_block("mr.head");
    let body = fb.create_block("mr.body");
    let same_code = fb.create_block("mr.code");
    let next = fb.create_block("mr.next");
    let found = fb.create_block("mr.found");
    let sh_head = fb.create_block("mr.shift.head");
    let sh_body = fb.create_block("mr.shift.body");
    let sh_done = fb.create_block("mr.shift.done");
    let done = fb.create_block("mr.done");
    fb.br(head);
    fb.switch_to(head);
    let jv = fb.load(j.clone(), i64t);
    let more = fb.cmp(CmpPred::Slt, jv.clone(), count.clone());
    fb.cond_br(more, body, done);
    fb.switch_to(body);
    let e = fb.elem_addr(items.clone(), func, jv.clone());
    let eca = fb.field_addr(e.clone(), fid, 0);
    let ecode = fb.load(eca, IrType::Ptr);
    let c_eq = fb.cmp(CmpPred::Eq, ecode, fcode);
    fb.cond_br(c_eq, same_code, next);
    fb.switch_to(same_code);
    let eta = fb.field_addr(e, fid, 1);
    let etarget = fb.load(eta, IrType::Ptr);
    let t_eq = fb.cmp(CmpPred::Eq, etarget, ftarget);
    fb.cond_br(t_eq, found, next);
    fb.switch_to(next);
    let jn = fb.bin(IrBin::Add, jv.clone(), int(1), i64t);
    fb.store(j.clone(), jn);
    fb.br(head);
    fb.switch_to(found);
    let last = fb.bin(IrBin::Sub, count.clone(), int(1), i64t);
    fb.br(sh_head);
    fb.switch_to(sh_head);
    let kv = fb.load(j.clone(), i64t);
    let more = fb.cmp(CmpPred::Slt, kv.clone(), last.clone());
    fb.cond_br(more, sh_body, sh_done);
    fb.switch_to(sh_body);
    let k1 = fb.bin(IrBin::Add, kv.clone(), int(1), i64t);
    let from = fb.elem_addr(items.clone(), func, k1.clone());
    let to = fb.elem_addr(items.clone(), func, kv);
    let ev = fb.load(from, func);
    fb.store(to, ev);
    fb.store(j.clone(), k1);
    fb.br(sh_head);
    fb.switch_to(sh_done);
    fb.store(pc, last);
    fb.br(done);
    fb.switch_to(done);
    fb.ret(None);
    m.add_function(fb.finish());

    // ── Dispose: free the buffer, reset to the empty event. ──
    let mut fb = FunctionBuilder::new("Multicast.Dispose", vec![this_param()], IrType::Void);
    let this = Value::Param(0);
    let pi = fb.field_addr(this.clone(), mid, fi);
    let items = fb.load(pi.clone(), IrType::Ptr);
    let had = fb.cmp(CmpPred::Ne, items.clone(), null());
    let free_b = fb.create_block("md.free");
    let done = fb.create_block("md.done");
    fb.cond_br(had, free_b, done);
    fb.switch_to(free_b);
    // N15: each subscriber whose target is a closure env (low bit set: the
    // target is env + 1) is owned by the event: free it, as upstream's
    // `Event.Dispose` deletes its delegates. A bound method's object is kept.
    let i_slot = fb.alloca(i64t);
    fb.store(i_slot.clone(), int(0));
    let pc0 = fb.field_addr(this.clone(), mid, fc);
    let n = fb.load(pc0, i64t);
    let head = fb.create_block("md.head");
    let body = fb.create_block("md.body");
    let chk = fb.create_block("md.chk");
    let fenv = fb.create_block("md.fenv");
    let next = fb.create_block("md.next");
    let fbuf = fb.create_block("md.fbuf");
    fb.br(head);
    fb.switch_to(head);
    let iv = fb.load(i_slot.clone(), i64t);
    let more = fb.cmp(CmpPred::Slt, iv.clone(), n);
    fb.cond_br(more, body, fbuf);
    fb.switch_to(body);
    let entry = fb.elem_addr(items.clone(), func, iv.clone());
    let ta = fb.field_addr(entry, fid, 1);
    let target = fb.load(ta, IrType::Ptr);
    let ti = fb.cast(CastKind::PtrToInt, target.clone(), i64t);
    let bit = fb.bin(IrBin::And, ti, int(1), i64t);
    let is_env = fb.cmp(CmpPred::Ne, bit, int(0));
    fb.cond_br(is_env, chk, next);
    fb.switch_to(chk);
    fb.br(fenv);
    fb.switch_to(fenv);
    let env = fb.elem_addr(target, IrType::U8, int(-1));
    fb.call("newbf_free", vec![env], IrType::Void);
    fb.br(next);
    fb.switch_to(next);
    let inext = fb.bin(IrBin::Add, iv, int(1), i64t);
    fb.store(i_slot, inext);
    fb.br(head);
    fb.switch_to(fbuf);
    fb.call("newbf_free", vec![items], IrType::Void);
    fb.br(done);
    fb.switch_to(done);
    fb.store(pi, null());
    let pc = fb.field_addr(this.clone(), mid, fc);
    fb.store(pc, int(0));
    let pcap = fb.field_addr(this, mid, fcap);
    fb.store(pcap, int(0));
    fb.ret(None);
    m.add_function(fb.finish());
}

fn emit_method_ref_thunk(thunk: &MethodRefThunk) -> Function {
    let mut ir_params: Vec<IrParam> = vec![IrParam {
        name: Some("$self".to_string()),
        ty: IrType::Ptr,
    }];
    ir_params.extend(thunk.params.iter().enumerate().map(|(i, t)| IrParam {
        name: Some(format!("p{i}")),
        ty: *t,
    }));
    let mut fb = FunctionBuilder::new(thunk.thunk_sym.clone(), ir_params, thunk.ret);
    // For a bound ref, `$self` (Param 0) is the receiver and leads the call
    // (the method's `this`); for a static ref it is dropped. The explicit params
    // always start at `Param(1)` (after `$self`).
    let mut args: Vec<Value> = Vec::with_capacity(thunk.params.len() + 1);
    if thunk.bound {
        args.push(Value::Param(0));
    }
    args.extend((0..thunk.params.len()).map(|i| Value::Param((i + 1) as u32)));
    let r = fb.call(thunk.callee.clone(), args, thunk.ret);
    if thunk.ret == IrType::Void {
        fb.ret(None);
    } else {
        fb.ret(Some(r));
    }
    fb.finish()
}

fn lower_items(
    items: &[Item],
    prefix: &str,
    src: &str,
    file_name: &str,
    structs: &StructTable,
    m: &mut Module,
) {
    for item in items {
        match item {
            Item::Namespace {
                body: Some(body), ..
            } => lower_items(body, prefix, src, file_name, structs, m),
            Item::Type(td) => lower_type(td, prefix, src, file_name, structs, m),
            _ => {} // using / delegate / type-alias / file-scoped ns / error
        }
    }
}

/// A method's lowered signature — its mangled symbol, return type, and
/// parameter types — so a same-type call (`Foo()`) resolves to `{prefix}Foo`
/// with the right signature instead of a defaulted external.
#[derive(Clone)]
struct MethodSig {
    full_name: String,
    ret: IrType,
    /// Parameter types in ABI order. For an instance method this includes the
    /// leading `this` (a `Ref` to the body); a static method has only its
    /// explicit params.
    params: Vec<IrType>,
    is_instance: bool,
    /// `Some(element type)` if the last explicit parameter is `params T[]`: the
    /// call site packs the trailing arguments into a fresh `T[]` for it.
    variadic: Option<IrType>,
    /// FV-T6b: per-EXPLICIT-parameter inner function signature `(ret, ptys)` for
    /// a `function R(P)` param, `None` otherwise. Indexed by *explicit* parameter
    /// position (parallel to the explicit args at a call site — the leading
    /// `this` of an instance method is NOT included). Lets the call site
    /// target-type an inline-lambda argument's params from the resolved callee
    /// signature (`xs.Map<int32>(x => x*10)`), since `params[i]` only records the
    /// erased `$Func` value-struct. Empty when no explicit param is a function
    /// type (the common case), so non-HOF signatures pay nothing.
    param_fn_sigs: Vec<Option<(IrType, Vec<IrType>)>>,
    /// N10: per explicit parameter, the source text of its default value
    /// (`int b = 5` → `Some("5")`). A call may omit a trailing run of
    /// defaulted params; `finish_args` lowers the omitted defaults.
    defaults: Vec<Option<String>>,
}

/// Whether `e` is a *target-typed pending* expression: a leading-dot dot-form
/// whose `IrType` is not known without a target type to construct it against.
/// Pure, no `self`, no emission, O(1) — a syntactic shape check only. This is
/// the single classification point for the targeted-call-args feature (§3.1).
///
/// Returns `true` for the three pending shapes:
///   - `Expr::DotIdent` — a bare `.Case`.
///   - `Expr::Call { callee: Expr::DotIdent, .. }` — covers *both* `.(args)`
///     (the ctor shorthand, callee name `"."`) *and* `.Case(args)` (an enum
///     case); we match the `DotIdent` callee regardless of its name, so an
///     *ambiguous* `.Case(payload)` is classified pending and can be resolved
///     against the now-known param type (§3.1 classification note).
///   - `Expr::Initializer { base: Expr::DotIdent, .. }` — the `.{ … }` form.
///
/// Returns `false` for everything else, including: ordinary expressions; a bare
/// `Expr::Tuple` (concrete for the first slice — it evaluates via `build_tuple`,
/// §3.6); `ref`/`out` (a `Prefix`, which never wraps a pending form since a
/// dot-form is never an lvalue); and a *qualified* `Enum.Case(…)` / `Type.{ … }`
/// (those have a concrete base and resolve without a target).
///
/// `src` is unused in the first slice but kept in the signature: when
/// `Expr::Named` (named call args) lands, this is the one place to look through
/// `Named` to its value (§5.1 / §10).
// TA-1 lands this classifier as the feature foundation; TA-3 wires its first
// production caller — the `has_pending` fork at the head of `lower_method_call`.
fn arg_is_pending(e: &Expr, src: &str) -> bool {
    match e {
        // N11: bare `default` and `(.)x` take the formal's type.
        Expr::Ident(s) if s.text(src) == "default" => true,
        Expr::Cast { ty: AstType::Var(_), .. } => true,
        Expr::Prefix { kw: PrefixKw::New | PrefixKw::Scope, operand, .. } => is_dot_new_operand(operand, src),
        // bare `.Case`
        Expr::DotIdent { .. } => true,
        // `.{ … }` (a `DotIdent`-based initializer; `new T() { … }` / `Type { … }`
        // have a concrete base and stay concrete).
        Expr::Initializer { base, .. } => is_dot_init_base(base),
        // BOTH `.(args)` (callee name `"."`) and `.Case(args)` (callee a case
        // name): match the `DotIdent` callee regardless of its name. A qualified
        // `Enum.Case(args)` has a `Member`/`Ident` callee, not a `DotIdent`, so
        // it stays concrete.
        Expr::Call { callee, .. } => matches!(&**callee, Expr::DotIdent { .. }),
        _ => false,
    }
}

/// The *syntactic kind* of a pending (target-typed dot-form) argument, carrying
/// only what the shape gate (§3.2) needs to decide compatibility with a formal
/// param type — never an `IrType` (pending-ness is syntactic; the type is the
/// formal's, decided at resolution). Sema-local; never leaks into IR.
///
///  - `Ctor` — `.(args)`: compatible only with a value-struct `Struct(id)`.
///  - `Initializer` — `.{ … }`: compatible only with `Struct(id)` for the first
///    slice (a `Ref(id)` class-init is the §10 follow-up).
///  - `EnumCase(case)` — bare `.Case` / `.Case(payload)`: compatible only with a
///    payload-enum `Struct(id)` whose case set contains `case`. The borrowed name
///    is read from `src` at classification time and lives as long as the AST.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PendingKind<'a> {
    Ctor,
    Initializer,
    EnumCase(&'a str),
    /// N11: bare `default` or a `(.)x` cast — takes any formal type.
    Any,
    /// N11: `new .(…)` / `scope .(…)` — takes a class formal.
    NewDot,
}

/// A classified argument slot for shape-gated resolution (§3.1): a `Concrete`
/// slot already lowered to a known `IrType` (scored by [`type_affinity`]), or a
/// `Pending` dot-form whose type is the formal's, gated by [`PendingKind`].
/// Sema-local and stack-lived during one call's resolution; never stored in
/// `StructTable` and never an IR type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ArgShape<'a> {
    Concrete(IrType),
    Pending(PendingKind<'a>),
}

/// Classify a *pending* argument expression into its [`PendingKind`] (the
/// companion to [`arg_is_pending`] for the shape gate). Returns `None` for a
/// concrete expression — exactly the cases [`arg_is_pending`] returns `false`
/// for, so the two stay in lockstep. Pure, syntactic, O(1): the `.(args)` ctor
/// shorthand is the `Call(DotIdent ".")` form; any other `Call(DotIdent name)`
/// or a bare `DotIdent` is a case form (named `name`); a `DotIdent`-based
/// `Initializer` is `.{ … }`.
// Wired into the call sites' `has_pending` fork in TA-3 (via `lower_args_phase1`).
/// N9: an initializer's base that takes its type from the target: `.` in
/// `.{ … }`, or `.(args)` in `.() { … }`.
fn is_dot_init_base(base: &Expr) -> bool {
    match base {
        Expr::DotIdent { .. } => true,
        Expr::Call { callee, .. } => matches!(&**callee, Expr::DotIdent { .. }),
        _ => false,
    }
}

fn pending_kind<'a>(e: &'a Expr, src: &'a str) -> Option<PendingKind<'a>> {
    match e {
        Expr::Ident(s) if s.text(src) == "default" => Some(PendingKind::Any),
        Expr::Cast { ty: AstType::Var(_), .. } => Some(PendingKind::Any),
        Expr::Prefix { kw: PrefixKw::New | PrefixKw::Scope, operand, .. } if is_dot_new_operand(operand, src) => {
            Some(PendingKind::NewDot)
        }
        // bare `.Case`
        Expr::DotIdent { name, .. } => Some(PendingKind::EnumCase(name.text(src))),
        // `.{ … }` (DotIdent base only)
        Expr::Initializer { base, .. } if is_dot_init_base(base) => {
            Some(PendingKind::Initializer)
        }
        // `.(args)` (callee `"."`) vs `.Case(args)` (callee a case name)
        Expr::Call { callee, .. } => match &**callee {
            Expr::DotIdent { name, .. } => {
                let n = name.text(src);
                if n == "." {
                    Some(PendingKind::Ctor)
                } else {
                    Some(PendingKind::EnumCase(n))
                }
            }
            _ => None,
        },
        _ => None,
    }
}

/// The shape gate (§3.2): can a pending arg of `kind` target-type to formal
/// param `f`? `Compatible` contributes a small +1 bonus (below an exact concrete
/// match of +2); `Incompatible` DISQUALIFIES the whole candidate. This is
/// correctness blocker #2: an incompatible pending slot must remove the
/// candidate, not score 0 and silently pick a wrong overload that back-fills
/// against the wrong param type.
///
/// `structs` is needed only for the enum-case set membership check; the ctor /
/// initializer kinds gate purely on the formal being a value `Struct(_)`.
/// N13: whether explicit parameter `k` of `c` is an int-backed enum that has
/// the pending `.Case`'s name.
fn int_enum_param_has_case(structs: &StructTable, c: &MethodSig, k: usize, kind: PendingKind) -> bool {
    let PendingKind::EnumCase(case) = kind else { return false };
    structs
        .param_enum_tys
        .get(&c.full_name)
        .and_then(|v| v.get(k))
        .filter(|n| !structs.payload_enums.contains_key(n.as_str()))
        .and_then(|n| structs.enums.get(n.as_str()))
        .is_some_and(|cases| cases.contains_key(case))
}

fn pending_shape_compatible(kind: PendingKind, f: IrType, structs: &StructTable) -> bool {
    match kind {
        // `.(args)`: a value-struct ctor shorthand — only a value `Struct(id)`.
        // A `Ref` (class), int/float/ptr/void all disqualify.
        PendingKind::Ctor => matches!(f, IrType::Struct(_)),
        PendingKind::Any => true,
        PendingKind::NewDot => {
            matches!(f, IrType::Ref(id) if matches!(structs.kinds.get(id.0 as usize), Some(StructKind::Ref)))
        }
        // `.{ … }`: first slice only constructs against a value `Struct(id)`
        // (the `Ref(id)` class-init is the §10 follow-up; keep `Struct` only).
        PendingKind::Initializer => matches!(f, IrType::Struct(_)),
        // `.Case` / `.Case(payload)`: only a payload-enum `Struct(id)` whose case
        // set actually contains `case`. A non-enum struct, a class, or a primitive
        // disqualifies; so does an enum that lacks this case.
        PendingKind::EnumCase(case) => match f {
            IrType::Struct(id) => structs
                .enum_cases
                .get(&id)
                .is_some_and(|cases| cases.iter().any(|(n, _, _)| n == case)),
            _ => false,
        },
    }
}

/// Pick the best-matching overload from `cands` (all sharing a name) for the
/// given argument types — the receiver is *not* among `arg_tys`. An instance
/// candidate matches against its params past the leading `this`; it's eligible
/// only at a member-call site (`members`), since a `this`-less site (a bare or
/// `Type.M` call) has no receiver to pass. Among arity-matching candidates the
/// one with the most exact type matches wins; ties keep the first registered (a
/// coercion bridges any non-exact arg, so arity alone resolves a lone overload).
/// N4: what a bare (non-local) name resolves to inside a type's body.
enum BareName {
    /// An instance field: lowered as `this.name`.
    Field,
    /// An instance property (a `get_`/`set_` accessor): lowered as `this.name`.
    Property,
    /// A static field: the global symbol and its type.
    Static(String, IrType),
}

/// `this.name` synthesized for a bare field / instance-method name (N4).
fn implicit_this_member(s: Span) -> Expr {
    Expr::Member {
        span: s,
        base: Box::new(Expr::This(s)),
        name: s,
        conditional: false,
    }
}

thread_local! {
    /// N4: lowering-time diagnostics (an unresolved bare name). The lowerer has
    /// no diagnostic sink of its own; `lower_program` clears this on entry and
    /// moves it into `Module::diagnostics` on exit. Thread-local, so parallel
    /// test threads never mix their messages.
    static LOWER_DIAGS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// N10: the source text of each parameter's default value, if any.
fn param_default_texts(params: &[AstParam], src: &str) -> Vec<Option<String>> {
    params
        .iter()
        .map(|p| {
            p.default.as_ref().and_then(|e| {
                let sp = e.span();
                src.get(sp.lo as usize..sp.hi as usize).map(str::to_string)
            })
        })
        .collect()
}

fn pick_overload<'s>(
    cands: &'s [MethodSig],
    arg_tys: &[IrType],
    members: bool,
) -> Option<&'s MethodSig> {
    // The all-concrete case of the shape-gated resolver. With every slot
    // `Concrete`, `pick_overload_partial` scores by `type_affinity`, applies the
    // identical variadic penalty + tie-break, and never disqualifies (the shape
    // gate only fires on `Pending` slots), so it is byte-for-byte the old
    // behavior. `structs` is unused on the all-concrete path (the enum-case gate
    // only reads it for `Pending(EnumCase)` slots), so a default table is sound.
    let shapes: Vec<ArgShape> = arg_tys.iter().map(|t| ArgShape::Concrete(*t)).collect();
    pick_overload_shapes(cands, &shapes, members, &StructTable::default(), false)
}

/// N10: as [`pick_overload`], but a candidate may also match by omitting a
/// trailing run of defaulted params. The caller must append the defaults
/// (`Lowerer::append_defaults`).
fn pick_overload_dflt<'s>(
    cands: &'s [MethodSig],
    arg_tys: &[IrType],
    members: bool,
) -> Option<&'s MethodSig> {
    let shapes: Vec<ArgShape> = arg_tys.iter().map(|t| ArgShape::Concrete(*t)).collect();
    pick_overload_shapes(cands, &shapes, members, &StructTable::default(), true)
}

/// Shape-gated generalization of [`pick_overload`] over a *sparse* shape vector
/// (§3.1/§3.2): each slot is either `Concrete(IrType)` (scored by
/// [`type_affinity`], exactly as `pick_overload`) or `Pending(kind)` (a
/// target-typed dot-form whose type isn't known yet). A pending slot is run
/// through the SHAPE GATE against its formal param type
/// ([`pending_shape_compatible`]): **compatible → +1 bonus** (below an exact
/// concrete match of +2, so it breaks ties toward the candidate it can target
/// without outranking a better concrete match elsewhere); **incompatible →
/// DISQUALIFY the candidate entirely** (correctness blocker #2 — never score 0
/// and silently pick a wrong overload).
///
/// Arity rules are unchanged from `pick_overload`: a `params T[]` matches any
/// count at/above its fixed params (flat penalty 1); a normal method needs an
/// exact count. Only the fixed leading params are scored/gated (the variadic
/// tail is back-filled against `elem` in `finish_args`). Ties keep the first
/// registered. `pick_overload` delegates here with all-`Concrete` shapes.
fn pick_overload_partial<'s>(
    cands: &'s [MethodSig],
    arg_shapes: &[ArgShape],
    members: bool,
    structs: &StructTable,
) -> Option<&'s MethodSig> {
    // Every caller emits through `finish_args`, which appends defaults.
    pick_overload_shapes(cands, arg_shapes, members, structs, true)
}

fn pick_overload_shapes<'s>(
    cands: &'s [MethodSig],
    arg_shapes: &[ArgShape],
    members: bool,
    structs: &StructTable,
    allow_defaults: bool,
) -> Option<&'s MethodSig> {
    let mut best: Option<(&MethodSig, u32)> = None;
    'cand: for c in cands {
        if c.is_instance && !members {
            continue;
        }
        let formal: &[IrType] = if c.is_instance {
            &c.params[1..]
        } else {
            &c.params[..]
        };
        // A `params T[]` method matches any arg count at or above its fixed params
        // (everything past them packs into the `T[]`); a normal one needs an exact
        // count. Only the fixed leading params are scored, and a variadic match
        // takes a flat penalty so an exact non-variadic overload wins a tie.
        let (fixed, penalty) = match c.variadic {
            Some(_) if arg_shapes.len() + 1 >= formal.len() => (formal.len() - 1, 1),
            Some(_) => continue,
            None if formal.len() == arg_shapes.len() => (formal.len(), 0),
            // N10: omitted trailing params that all have defaults.
            None if allow_defaults
                && formal.len() > arg_shapes.len()
                && (arg_shapes.len()..formal.len())
                    .all(|i| c.defaults.get(i).is_some_and(|d| d.is_some())) =>
            {
                (arg_shapes.len(), 1)
            }
            None => continue,
        };
        // Score the fixed leading params zipped with the slots (truncating to the
        // shorter, exactly as the old `formal[..fixed].zip(arg_tys)`): a concrete
        // slot scores by `type_affinity`; a pending slot applies the shape gate —
        // +1 if it can target-type to `f`, otherwise the candidate is disqualified.
        let mut raw: u32 = 0;
        for (k, (f, s)) in formal[..fixed].iter().zip(arg_shapes).enumerate() {
            raw += match s {
                ArgShape::Concrete(a) => type_affinity(*f, *a),
                ArgShape::Pending(kind) => {
                    if pending_shape_compatible(*kind, *f, structs)
                        || int_enum_param_has_case(structs, c, k, *kind)
                    {
                        1
                    } else {
                        continue 'cand; // incompatible pending slot → disqualify
                    }
                }
            };
        }
        let score = raw.saturating_sub(penalty);
        if best.is_none_or(|(_, bs)| score > bs) {
            best = Some((c, score));
        }
    }
    best.map(|(c, _)| c)
}

/// How well an argument type fits a parameter type for overload ranking: an
/// exact match beats a same-category match (int↔int of any width, float↔float,
/// pointer↔pointer) beats no relation. So an `int` argument prefers an `int`
/// parameter over a `String` one even when neither is the exact width.
fn type_affinity(f: IrType, a: IrType) -> u32 {
    if f == a {
        2
    } else if (f.is_int() && a.is_int())
        || (f.is_float() && a.is_float())
        || (f.is_pointer() && a.is_pointer())
    {
        1
    } else {
        0
    }
}

/// The source symbol of a binary operator, for matching a user-defined
/// `operator <sym>` overload. `None` for operators that don't overload this way
/// in the kernel (`&&`/`||`, ranges, `case`, `<=>`, `??`).
fn operator_symbol(op: AstBin) -> Option<&'static str> {
    Some(match op {
        AstBin::Add => "+",
        AstBin::Sub => "-",
        AstBin::Mul => "*",
        AstBin::Div => "/",
        AstBin::Mod => "%",
        AstBin::BitAnd => "&",
        AstBin::BitOr => "|",
        AstBin::BitXor => "^",
        AstBin::Shl => "<<",
        AstBin::Shr => ">>",
        AstBin::Eq => "==",
        AstBin::Ne => "!=",
        AstBin::Lt => "<",
        AstBin::Le => "<=",
        AstBin::Gt => ">",
        AstBin::Ge => ">=",
        AstBin::Compare => "<=>",
        _ => return None,
    })
}

/// The source symbol of a prefix unary operator, for matching a user-defined
/// one-arg `operator <sym>`. `None` for prefixes that don't overload this way.
fn unary_operator_symbol(op: UnOp) -> Option<&'static str> {
    Some(match op {
        UnOp::Neg => "-",
        UnOp::Not => "!",
        UnOp::BitNot => "~",
        _ => return None,
    })
}

/// A compact, deterministic encoding of a parameter-type list, used to suffix
/// the mangled symbol of an overloaded method so each overload is distinct
/// (e.g. `Append(char8)` vs `Append(String)` → `…$i8` vs `…$R3`).
fn type_codes(tys: &[IrType]) -> String {
    let mut s = String::new();
    for t in tys {
        match t {
            IrType::Void => s.push('v'),
            IrType::Bool => s.push('b'),
            IrType::Int { bits, signed } => {
                s.push(if *signed { 'i' } else { 'u' });
                s.push_str(&bits.to_string());
            }
            IrType::Float { bits } => {
                s.push('f');
                s.push_str(&bits.to_string());
            }
            IrType::Ptr => s.push('p'),
            IrType::Ref(id) => {
                s.push('R');
                s.push_str(&id.0.to_string());
            }
            IrType::Struct(id) => {
                s.push('S');
                s.push_str(&id.0.to_string());
            }
        }
    }
    s
}

/// MS-T7: the **1-based** source line of a span's start within `src` (counting
/// `\n`s before `span.lo`). Used to label a heap-allocation site `<function> @
/// file:line`. Returns `1` when the span lies outside `src` (e.g. a span from a
/// different file than the body's `src`, defensively clamped).
fn line_of(src: &str, span: Span) -> u32 {
    let lo = span.lo as usize;
    if lo > src.len() {
        return 1;
    }
    1 + src.as_bytes()[..lo].iter().filter(|&&b| b == b'\n').count() as u32
}

fn lower_type(
    td: &TypeDecl,
    prefix: &str,
    src: &str,
    file_name: &str,
    structs: &StructTable,
    m: &mut Module,
) {
    let _sg = crate::scope::enter_decl(td);
    // A generic *template* is never lowered directly — only its monomorphs
    // (driven from `structs.monos` in `lower_program`) are.
    if !td.generic_params.is_empty() {
        return;
    }
    let new_prefix = format!("{prefix}{}.", td.name.text(src));
    // An interface is a registered type (IT-T1). IT-T6 now resolves its id as
    // the owner so a DEFAULT-bodied interface method (`int32 D() { … }`) lowers
    // through `lower_method` with `this : Ref(iface_id)`, emitted under the
    // symbol `{IFace.prefix}{Method}` (e.g. `I.D`) — exactly the symbol IT-T3
    // wrote into the itable slot via `idefaults`, so the slot resolves to a real
    // function. An ABSTRACT (body-less) interface method has `MethodBody::None`,
    // so `lower_method` returns `None` and emits nothing — only defaults emit.
    // (Interfaces have no ctors/dtors/fields, and `methods[iface]` is empty —
    // defaults are deliberately kept out of it — so `lower_type_at`'s symbol
    // lookup falls back to the `{prefix}{name}` form, reconciling with the slot
    // symbol. A bare sibling call inside a default body routes to interface
    // dispatch on `this`, handled in the bare-call path.)
    let owner_id = structs.by_name.raw(&crate::scope::reg_name(td, src)).copied();
    lower_type_at(td, owner_id, &new_prefix, &[], src, file_name, structs, m);
}

/// Lower `td`'s methods/ctors/dtor at `owner_id` under `prefix`, resolving
/// generic type-parameters through `env`. Ordinary types pass `env = &[]` and
/// their own id; monomorphs pass the instantiation's id/prefix/env.
#[allow(clippy::too_many_arguments)] // per-type lowering entry: threaded context
fn lower_type_at(
    td: &TypeDecl,
    owner_id: Option<StructId>,
    prefix: &str,
    env: TyEnv,
    src: &str,
    file_name: &str,
    structs: &StructTable,
    m: &mut Module,
) {
    let _sg = crate::scope::enter_decl(td);
    let new_prefix = prefix;
    // The type's own method table (this-aware, built in the pre-pass) resolves
    // same-type bare calls; an empty map covers unregistered types (interfaces).
    let empty: HashMap<String, Vec<MethodSig>> = HashMap::new();
    let sigs: &HashMap<String, Vec<MethodSig>> = match owner_id {
        Some(id) => &structs.methods[id.0 as usize],
        None => &empty,
    };
    // N8: the non-constant instance field initializers, as one
    // `{prefix}$finit(this)` method of `this.f = <init>;` statements.
    let finit = owner_id.and_then(|id| {
        if td.kind == TypeKind::Extension {
            let suffix = ext_finit_suffix(td);
            structs
                .field_init_ext
                .get(&id)?
                .iter()
                .find(|(s, _)| *s == suffix)
                .map(|(s, n)| (s.clone(), n))
        } else {
            structs.field_init_dyn.get(&id).map(|n| ("$finit".to_string(), n))
        }
    });
    if let Some(id) = owner_id
        && let Some((finit_suffix, names)) = finit
    {
        let stmts: Vec<Stmt> = td
            .members
            .iter()
            .filter_map(|m| match m {
                Member::Field { name, init: Some(e), .. } if names.iter().any(|n| n == name.text(src)) => {
                    Some(Stmt::Expr {
                        span: *name,
                        expr: Expr::Assign {
                            span: *name,
                            op: AssignOp::Assign,
                            target: Box::new(Expr::Member {
                                span: *name,
                                base: Box::new(Expr::This(*name)),
                                name: *name,
                                conditional: false,
                            }),
                            value: Box::new(e.clone()),
                        },
                    })
                }
                _ => None,
            })
            .collect();
        // N12: then the initializer blocks `this { … }`, in order.
        let mut stmts = stmts;
        if td.kind != TypeKind::Extension {
            let _sg = crate::scope::enter_decl(td);
            for m in &td.members {
                if let Member::Constructor { span, body: MethodBody::Block(b), .. } = m
                    && is_init_block(*span, src)
                {
                    stmts.push(b.clone());
                }
            }
        }
        if !stmts.is_empty() {
            let body = MethodBody::Block(Stmt::Block { span: td.name, stmts });
            if let Some(func) = lower_method(
                format!("{new_prefix}{finit_suffix}"),
                IrType::Void,
                &[],
                &body,
                src,
                sigs,
                structs,
                Some(IrType::Ref(id)),
                env,
                &[],
                owner_id,
                None,
                None,
                None,
                file_name,
                &mut m.alloc_sites,
            ) {
                m.add_function(func);
            }
        }
    }
    // N12: each field destructor `~ stmt` lowers as `{prefix}$fdtor{name}(this)`
    // with `_` naming the field; the type's `$dtor` calls them on exit (one is
    // synthesized here when the type declares no `~this()`).
    let mut fdtors: Vec<String> = Vec::new();
    if let Some(id) = owner_id {
        for member in &td.members {
            let Member::Field { name, dtor: Some(body), modifiers, .. } = member else { continue };
            if modifiers.iter().any(|(mo, _)| matches!(mo, Modifier::Static | Modifier::Const)) {
                continue;
            }
            let nm = name.text(src);
            let Some(fi) = structs.defs[id.0 as usize].fields.iter().rposition(|f| f.name == nm) else {
                continue;
            };
            let full_name = format!("{new_prefix}$fdtor{nm}");
            DTOR_SETUP.with(|d| *d.borrow_mut() = Some((Vec::new(), Some(fi as u32))));
            let mb = MethodBody::Block((**body).clone());
            if let Some(func) = lower_method(
                full_name.clone(),
                IrType::Void,
                &[],
                &mb,
                src,
                sigs,
                structs,
                Some(IrType::Ref(id)),
                env,
                &[],
                owner_id,
                None,
                None,
                None,
                file_name,
                &mut m.alloc_sites,
            ) {
                m.add_function(func);
                fdtors.push(full_name);
            }
        }
        let has_dtor = td.members.iter().any(|m| matches!(m, Member::Destructor { .. }));
        if !fdtors.is_empty() && !has_dtor {
            let calls = dtor_exit_calls(structs, id, &fdtors);
            DTOR_SETUP.with(|d| *d.borrow_mut() = Some((calls, None)));
            let empty = MethodBody::Block(Stmt::Block { span: td.name, stmts: Vec::new() });
            if let Some(func) = lower_method(
                format!("{new_prefix}$dtor"),
                IrType::Void,
                &[],
                &empty,
                src,
                sigs,
                structs,
                Some(IrType::Ref(id)),
                env,
                &[],
                owner_id,
                None,
                None,
                None,
                file_name,
                &mut m.alloc_sites,
            ) {
                m.add_function(func);
            }
        }
    }
    for member in &td.members {
        match member {
            Member::Method {
                return_ty,
                name,
                params,
                body,
                modifiers,
                generic_params,
                attributes,
                ..
            } => {
                // A generic method is emitted only as monomorphs (step 7); its
                // `T` is unresolved in the ordinary lowering env, so skip it.
                if !generic_params.is_empty() {
                    continue;
                }
                // Reuse the table's mangled symbol (it disambiguates overloads)
                // by matching this overload's explicit parameter types; fall back
                // to the plain name for unregistered types (generics/interfaces).
                let explicit: Vec<IrType> = params
                    .iter()
                    .map(|p| param_ir_ty(p, src, structs, env))
                    .collect();
                // N3: an explicit interface impl emits under the symbol its
                // `explicit_impls` entry carries (distinct when a same-named
                // regular method exists — see `fill_members_at`).
                let explicit_sym = match member {
                    Member::Method {
                        explicit_iface: Some(iface_ty),
                        ..
                    } => match (owner_id, lower_ty_env(iface_ty, src, structs, env)) {
                        (Some(oid), IrType::Ref(iid)) => structs
                            .explicit_impls
                            .get(&(oid, iid, name.text(src).to_string()))
                            .map(|s| s.full_name.clone()),
                        _ => None,
                    },
                    _ => None,
                };
                let full_name = explicit_sym.or_else(|| sigs
                    .get(name.text(src))
                    .and_then(|cands| {
                        cands.iter().find(|s| {
                            let formal: &[IrType] = if s.is_instance {
                                &s.params[1..]
                            } else {
                                &s.params[..]
                            };
                            formal == explicit.as_slice()
                        })
                    })
                    .map(|s| s.full_name.clone()))
                    .unwrap_or_else(|| format!("{new_prefix}{}", name.text(src)));
                // FV-T3: a `function R(P)` *return type* is a closure-carrying
                // position, so it lowers to `$Func` (`lower_value_ty`) — letting
                // `Return` coerce a produced function value to a `Func$` ret (a
                // no-op) rather than `undef` it. Delegate-gated.
                let ret = lower_value_ty(return_ty, src, structs, env);
                // Instance methods take a leading `this`; static ones don't.
                let is_static = modifiers
                    .iter()
                    .any(|(mo, _)| matches!(mo, Modifier::Static));
                let mut this_ty = match owner_id {
                    Some(id) if !is_static => Some(IrType::Ref(id)),
                    _ => None,
                };
                // N12: a plain enum's method: `this` is the int32 value, or a
                // pointer to it in a `mut` method.
                let mut full_name = full_name;
                if owner_id.is_none()
                    && td.kind == TypeKind::Enum
                    && let Some(em) = structs
                        .enum_methods.raw(&crate::scope::reg_name(td, src))
                        .and_then(|v| v.iter().find(|e| e.name == name.text(src) && e.params == explicit))
                {
                    full_name = em.sym.clone();
                    if !em.is_static {
                        this_ty = Some(if em.is_mut { IrType::Ptr } else { I32 });
                        MUT_THIS.with(|c| c.set(em.is_mut));
                    }
                }
                // A `[Comptime]` method is compile-time-only: record its symbol so
                // the comptime fold pass JIT-evaluates it and folds its call sites
                // into literals (then drops the function from the final program).
                if has_comptime_attr(attributes, src) {
                    m.comptime.push(full_name.clone());
                }
                // CB-T3: a `[Comptime, EmitGenerator]` method is a comptime member
                // *emission* generator. Record an `EmitJob` keyed by the owner's
                // qualified name (the cross-round routing key — StructIds shift
                // between emission rounds, names do not) and the generator's
                // mangled symbol (which CB-T4 will JIT-run). It is STILL pushed to
                // `m.comptime` above so the fold/strip sweep drops it from the
                // final program. `emit_owner` is then passed to `lower_method` so
                // the body's `Compiler.EmitTypeBody(text)` calls rewrite to the
                // `__newbf_ct_emit` host shim. (Empty for every current corpus
                // program — no corpus uses `[EmitGenerator]` — so this is inert.)
                let emit_owner = if comptime_emitter_of(attributes, src) {
                    // The owner's qualified name is `new_prefix` minus its
                    // trailing `.` (e.g. `Demo.Vec2.` → `Demo.Vec2`).
                    let owner_qual_name =
                        new_prefix.strip_suffix('.').unwrap_or(new_prefix).to_string();
                    m.emit_jobs.push(EmitJob {
                        owner_qual_name,
                        symbol: full_name.clone(),
                    });
                    // Declare the host emit shim once, with the EXACT C ABI the
                    // rewritten call lowers to and `newbf_comptime::__newbf_ct_emit`
                    // expects: `void __newbf_ct_emit(i32 owner, char8* ptr, i32
                    // len)`. The LLVM backend would `get_or_declare` it anyway, but
                    // an explicit, single declaration makes the IR self-describing
                    // (and `dump-ir` shows the shim that CB-T4 strips).
                    if !m.funcs.iter().any(|f| f.name == "__newbf_ct_emit") {
                        m.declare_extern(
                            "__newbf_ct_emit",
                            vec![
                                IrParam { name: None, ty: IrType::I32 },
                                IrParam { name: None, ty: IrType::Ptr },
                                IrParam { name: None, ty: IrType::I32 },
                            ],
                            IrType::Void,
                        );
                    }
                    // CR-T0: the sibling diagnostic marker the relaxed
                    // `try_lower_emit_type_body` emits for a `Compiler.EmitTypeBody`
                    // arg that is neither a string literal nor a `Ref(String)`
                    // (R4 — diagnostic, never a silent decline into the stub). Same
                    // `void(i32, char8*, i32)` C ABI as the emit shim; declared here
                    // so the IR is self-describing, stripped alongside the emit shim
                    // by `newbf-comptime`'s `strip_emitter_and_shim`. No corpus
                    // program hits the error path, so this declaration is inert for
                    // every current program (only ever present in a generator-owning
                    // module, and there only as an unused extern).
                    if !m.funcs.iter().any(|f| f.name == "__newbf_ct_emit_error") {
                        m.declare_extern(
                            "__newbf_ct_emit_error",
                            vec![
                                IrParam { name: None, ty: IrType::I32 },
                                IrParam { name: None, ty: IrType::Ptr },
                                IrParam { name: None, ty: IrType::I32 },
                            ],
                            IrType::Void,
                        );
                    }
                    // The owner-id literal sema injects into the rewritten call is
                    // the owner's current dense `StructId` (resolved back to the
                    // qual-name via CB-T4's per-round `name → id` map). A generator
                    // with no resolvable owner id (e.g. an interface/template
                    // context) records the job but skips the body rewrite.
                    owner_id
                } else {
                    None
                };
                if let Some(func) = lower_method(
                    full_name,
                    ret,
                    params,
                    body,
                    src,
                    sigs,
                    structs,
                    this_ty,
                    env,
                    &[],
                    owner_id,
                    ret_fn_sig_of_ty(return_ty, src, structs, env),
                    Some(return_ty), // N8: the declared return type (an int-backed enum target-types `.Case`)
                    emit_owner,
                    file_name,
                    &mut m.alloc_sites,
                ) {
                    m.add_function(func);
                }
            }
            // Constructors/destructors lower like instance methods with a
            // leading `this` (a reference to the body); `new`/`delete` call
            // them by the `$ctor`/`$dtor` mangled names recorded in the table.
            Member::Constructor { span, .. } if is_init_block(*span, src) => {}
            Member::Constructor { params, body, span, .. } => {
                if let Some(id) = owner_id {
                    // N9: the symbol registered for this declaration.
                    // (Only its `$ctor…` suffix: a nested type of a generic
                    // lowers once per instantiation, under that prefix.)
                    let full_name = structs
                        .ctor_decls
                        .get(&(id, span.file.0, span.lo))
                        .and_then(|n| n.rfind("$ctor").map(|i| format!("{new_prefix}{}", &n[i..])))
                        .unwrap_or_else(|| format!("{new_prefix}$ctor{}", params.len()));
                    let this = Some(IrType::Ref(id));
                    if let Some(func) = lower_method(
                        full_name,
                        IrType::Void,
                        params,
                        body,
                        src,
                        sigs,
                        structs,
                        this,
                        env,
                        &[],
                        owner_id,
                        None,
                        None, // N8: the declared return type (an int-backed enum target-types `.Case`)
                        None, // CB-T3: a constructor is never an emit generator.
                        file_name,
                        &mut m.alloc_sites,
                    ) {
                        m.add_function(func);
                    }
                }
            }
            Member::Destructor { body, .. } => {
                if let Some(id) = owner_id {
                    let full_name = format!("{new_prefix}$dtor");
                    let this = Some(IrType::Ref(id));
                    let calls = dtor_exit_calls(structs, id, &fdtors);
                    DTOR_SETUP.with(|d| *d.borrow_mut() = Some((calls, None)));
                    if let Some(func) = lower_method(
                        full_name,
                        IrType::Void,
                        &[],
                        body,
                        src,
                        sigs,
                        structs,
                        this,
                        env,
                        &[],
                        owner_id,
                        None,
                        None, // N8: the declared return type (an int-backed enum target-types `.Case`)
                        None, // CB-T3: a destructor is never an emit generator.
                        file_name,
                        &mut m.alloc_sites,
                    ) {
                        m.add_function(func);
                    }
                }
            }
            Member::Nested(nested) => {
                lower_type(nested, new_prefix, src, file_name, structs, m)
            }
            Member::Property {
                ty,
                name,
                accessors,
                modifiers,
                index_params,
                ..
            } => {
                // Lower each `get`/`set` accessor as the `get_{Name}`/`set_{Name}`
                // method the pre-pass registered. A computed accessor lowers its
                // AST body via `lower_method` (sees `this` like any instance
                // method); an auto accessor has no body, so we synthesize a
                // trivial read/write of the backing field `{Name}$prop`. An
                // indexer's bracket params (`this[i]`) are the accessor's explicit
                // params — bound in the body just like a method's.
                let nm = name.text(src);
                let is_static = modifiers
                    .iter()
                    .any(|(mo, _)| matches!(mo, Modifier::Static));
                let this_ty = match owner_id {
                    Some(id) if !is_static => Some(IrType::Ref(id)),
                    _ => None,
                };
                let ret = lower_ty_env(ty, src, structs, env);
                // Index of the synthesized backing field (instance auto-props
                // only); `None` for computed or static properties.
                let backing = format!("{}$prop", nm);
                let bidx = owner_id
                    .and_then(|oid| {
                        structs.defs[oid.0 as usize]
                            .fields
                            .iter()
                            .position(|f| f.name == backing)
                    })
                    .map(|p| p as u32);
                for acc in accessors {
                    if matches!(acc.kind, AccessorKind::Get)
                        && !matches!(acc.body, MethodBody::None)
                    {
                        let full_name = format!("{new_prefix}get_{nm}");
                        if let Some(func) = lower_method(
                            full_name,
                            ret,
                            index_params,
                            &acc.body,
                            src,
                            sigs,
                            structs,
                            this_ty,
                            env,
                            &[],
                            owner_id,
                            None,
                            Some(ty), // N8: the declared return type (an int-backed enum target-types `.Case`)
                            None, // CB-T3: a property accessor is never an emit generator.
                            file_name,
                            &mut m.alloc_sites,
                        ) {
                            m.add_function(func);
                        }
                    }
                    // Auto getter: synthesize `get_{Name}(this) = this.{Name}$prop`.
                    if matches!(acc.kind, AccessorKind::Get)
                        && matches!(acc.body, MethodBody::None)
                        && let (Some(oid), Some(idx)) = (owner_id, bidx)
                    {
                        let pty = lower_ty_env(ty, src, structs, env);
                        let mut fb = FunctionBuilder::new(
                            format!("{new_prefix}get_{nm}"),
                            vec![IrParam {
                                name: Some("this".to_string()),
                                ty: IrType::Ref(oid),
                            }],
                            pty,
                        );
                        let p = fb.field_addr(Value::Param(0), oid, idx);
                        let v = fb.load(p, pty);
                        fb.ret(Some(v));
                        m.add_function(fb.finish());
                    }
                    // A computed `set` accessor lowers as `set_{Name}`, whose
                    // body sees an implicit `value` param of the property type
                    // (plus `this` like any instance method).
                    if matches!(acc.kind, AccessorKind::Set)
                        && !matches!(acc.body, MethodBody::None)
                    {
                        let pty = lower_ty_env(ty, src, structs, env);
                        let full_name = format!("{new_prefix}set_{nm}");
                        if let Some(func) = lower_method(
                            full_name,
                            IrType::Void,
                            index_params,
                            &acc.body,
                            src,
                            sigs,
                            structs,
                            this_ty,
                            env,
                            &[("value", pty)],
                            owner_id,
                            None,
                            None, // N8: the declared return type (an int-backed enum target-types `.Case`)
                            None, // CB-T3: a property accessor is never an emit generator.
                            file_name,
                            &mut m.alloc_sites,
                        ) {
                            m.add_function(func);
                        }
                    }
                    // Auto setter: synthesize `set_{Name}(this, value)` writing
                    // `value` into the backing field. `this` is Param(0), the
                    // implicit `value` is Param(1).
                    if matches!(acc.kind, AccessorKind::Set)
                        && matches!(acc.body, MethodBody::None)
                        && let (Some(oid), Some(idx)) = (owner_id, bidx)
                    {
                        let pty = lower_ty_env(ty, src, structs, env);
                        let mut fb = FunctionBuilder::new(
                            format!("{new_prefix}set_{nm}"),
                            vec![
                                IrParam {
                                    name: Some("this".to_string()),
                                    ty: IrType::Ref(oid),
                                },
                                IrParam {
                                    name: Some("value".to_string()),
                                    ty: pty,
                                },
                            ],
                            IrType::Void,
                        );
                        let p = fb.field_addr(Value::Param(0), oid, idx);
                        fb.store(p, Value::Param(1));
                        fb.ret(None);
                        m.add_function(fb.finish());
                    }
                }
            }
            _ => {} // fields / enum-cases — later
        }
    }
}

// Threads the per-type method table + program struct table alongside the
// signature; a context struct is a future cleanup, not worth the churn now.
#[allow(clippy::too_many_arguments)] // lowering entry: threaded method context
#[allow(clippy::too_many_arguments)] // the per-method lowering entry point
fn lower_method(
    full_name: String,
    ret: IrType,
    params: &[AstParam],
    body: &MethodBody,
    src: &str,
    methods: &HashMap<String, Vec<MethodSig>>,
    structs: &StructTable,
    this_ty: Option<IrType>,
    env: TyEnv,
    extra: &[(&str, IrType)],
    cur_type: Option<StructId>,
    // FV-T7: the inner `(ret, ptys)` of a `function R(P)` return type (`None`
    // otherwise), so a lambda in a `return` position can be target-typed. Set on
    // the `Lowerer` below; see `Lowerer.ret_fn_sig`.
    ret_fn_sig: Option<(IrType, Vec<IrType>)>,
    // N8: the declared return type, when there is one — an int-backed enum
    // return type lets a bare `return .Case;` resolve against it.
    ret_ast: Option<&AstType>,
    // CB-T3: `Some(owner_id)` when this method is a `[Comptime, EmitGenerator]`
    // generator owned by `owner_id`; the body's `Compiler.EmitTypeBody(text)`
    // calls are then rewritten to `__newbf_ct_emit(<owner_id as i32>, text.Ptr,
    // text.Len)`. `None` for every ordinary method/ctor/dtor (no rewrite).
    emit_owner: Option<StructId>,
    // MS-T7: the source file name (for the alloc-site table) and the module's
    // site table (mutably borrowed so each `new` records a module-global site).
    file_name: &str,
    alloc_sites: &mut Vec<AllocSite>,
) -> Option<Function> {
    // Body-less members (interface/abstract/extern) produce no IR yet.
    let body_stmt = match body {
        MethodBody::None => return None,
        other => other,
    };

    // Instance methods / ctors / dtors take a leading `this` (a reference to
    // the instance body); explicit params follow, so their LLVM `Param` index
    // is offset by one.
    let mut ir_params: Vec<IrParam> = Vec::new();
    if let Some(t) = this_ty {
        ir_params.push(IrParam {
            name: Some("this".to_string()),
            ty: t,
        });
    }
    // N14: a local function takes its captures' env first.
    let localfn = LOCALFN_SETUP.with(|c| c.borrow_mut().take());
    if localfn.is_some() {
        ir_params.push(IrParam {
            name: Some("$env".to_string()),
            ty: IrType::Ptr,
        });
    }
    ir_params.extend(params.iter().map(|p| IrParam {
        name: p.name.map(|s| s.text(src).to_string()),
        ty: param_ir_ty(p, src, structs, env),
    }));
    // Pre-named params with no source span (e.g. a setter's implicit `value`).
    ir_params.extend(extra.iter().map(|(n, t)| IrParam {
        name: Some(n.to_string()),
        ty: *t,
    }));

    let fb = FunctionBuilder::new(full_name, ir_params, ret);
    let mut lw = Lowerer::new(
        fb,
        ret,
        methods,
        structs,
        env,
        cur_type,
        file_name,
        alloc_sites,
    );
    lw.ret_fn_sig = ret_fn_sig;
    lw.ret_enum = ret_ast.and_then(|t| lw.enum_name_of_ty(t, src));
    lw.ret_arr_elem = match ret_ast {
        Some(t @ AstType::Array { .. }) => pointer_elem_env(t, src, structs, env),
        _ => None,
    };
    lw.ret_arg_enums = ret_ast.map(|t| ty_arg_enums(t, src, structs)).unwrap_or_default();
    lw.emit_owner = emit_owner;

    // Spill `this` into a slot at entry, recorded for `Expr::This`.
    let base = if this_ty.is_some() || localfn.is_some() { 1 } else { 0 };
    if let Some((lname, lsym, lret, lptys, caps)) = localfn {
        let envp = Value::Param(0);
        for (i, (n, t)) in caps.iter().enumerate() {
            let a = lw.fb.elem_addr(envp.clone(), IrType::Ptr, Value::int(i as i128, IrType::I64));
            let addr = lw.fb.load(a, IrType::Ptr);
            lw.bind(n, addr, *t, None);
        }
        // A recursive call passes the same env on.
        lw.local_fns.insert(lname, (lsym, lret, lptys, envp));
    }
    if MUT_THIS.with(|c| c.replace(false)) {
        // N12: a `mut` enum method's `this` is the caller's int32 in place.
        lw.this_slot = Some((Value::Param(0), I32));
    } else if let Some(t) = this_ty {
        let slot = lw.fb.alloca(t);
        lw.fb.store(slot.clone(), Value::Param(0));
        lw.this_slot = Some((slot, t));
    }
    // N12: a destructor's exit calls, a field destructor's `_`.
    if let Some((calls, field)) = DTOR_SETUP.with(|d| d.borrow_mut().take()) {
        lw.dtor_exit = calls;
        lw.dtor_exit_depth = lw.defers.len() + 1;
        if let (Some(fi), Some(id)) = (field, cur_type) {
            lw.scopes.push(HashMap::new());
            let fty = structs.defs[id.0 as usize].fields[fi as usize].ty;
            let fa = lw.fb.field_addr(Value::Param(0), id, fi);
            lw.bind("_", fa, fty, None);
            // N15: `~ _.Dispose()` of an event field.
            let fname = structs.defs[id.0 as usize].fields[fi as usize].name.clone();
            if let Some(sig) = structs.events.get(&(id, fname)) {
                lw.event_locals.insert("_".to_string(), sig.clone());
            }
        }
    }

    // Make parameters addressable: spill each into a stack slot at entry so
    // reads are `load`s and assignments just `store` (LLVM mem2reg cleans up).
    for (i, p) in params.iter().enumerate() {
        if let Some(nm) = &p.name {
            // A `ref`/`out` parameter arrives as a pointer to the caller's
            // storage (`Param` is already `Ptr`). Bind the name straight to that
            // pointer — no entry spill — so reads `load` and writes `store` go
            // *through* it, mutating the caller's variable. The bound value type
            // is the pointee, so an ordinary read/assign sees the value.
            if is_by_ref(p) {
                let pointee = lower_ty_env(&p.ty, src, structs, env);
                lw.bind(
                    nm.text(src),
                    Value::Param((i + base) as u32),
                    pointee,
                    None,
                );
                continue;
            }
            // FV-T3: the spill slot's type is the *param* IR type — a by-value
            // `function R(P)` param is the `$Func` value-struct, so the slot and
            // the `Value::Param` it stores agree (storing a `Func$` into a `Ptr`
            // slot would be an ABI mismatch).
            let ty = param_ir_ty(p, src, structs, env);
            let elem = pointer_elem_env(&p.ty, src, structs, env);
            let slot = lw.fb.alloca(ty);
            lw.fb.store(slot.clone(), Value::Param((i + base) as u32));
            lw.bind(nm.text(src), slot, ty, elem);
            lw.note_enum_local(nm.text(src), &p.ty, src);
            // A `T[]` parameter is an array: mark it so `a.Count`/`foreach`/`delete`
            // work on it just like an array local (the value is the elements
            // pointer; the length header rides 8 bytes behind it).
            if matches!(p.ty, AstType::Array { .. }) {
                lw.array_locals.insert(nm.text(src).to_string());
            }
            // A `function R(P)`-typed *parameter* is callable: record its
            // signature (under the monomorph env) so `name(args)` in the body
            // lowers to the uniform indirect call (§5.3). This is what lets a
            // higher-order method like `Map(self, f)` actually call its `f`. The
            // slot now holds a `$Func` value (FV-T3), so the call site loads
            // `code`/`target` from it; a `delegate`-typed param stays bare `Ptr`
            // (gated below) and is not callable through this path.
            if let AstType::Function {
                return_ty,
                params: fps,
                is_delegate: _,
                ..
            } = &p.ty
            {
                let fret = lower_value_ty(return_ty, src, structs, env);
                let fptys: Vec<IrType> = fps
                    .iter()
                    .map(|t| fn_param_ty(t, src, structs, env))
                    .collect();
                lw.fn_sigs.insert(nm.text(src).to_string(), (fret, fptys));
            } else if let Some(sig) = delegate_sig_of(&p.ty, src, structs, env) {
                // N4/DE-T1: a named-delegate param is callable like `function`.
                lw.fn_sigs.insert(nm.text(src).to_string(), sig);
            }
        }
    }
    // Bind pre-named extra params (no source span): their `Param` index follows
    // `this` and the explicit AstParams.
    for (j, (name, ty)) in extra.iter().enumerate() {
        let slot = lw.fb.alloca(*ty);
        lw.fb
            .store(slot.clone(), Value::Param((base + params.len() + j) as u32));
        lw.bind(name, slot, *ty, None);
    }

    match body_stmt {
        MethodBody::Block(stmt) => lw.stmt(stmt, src),
        MethodBody::Expr(expr) => {
            lw.fb.set_cur_span(Some(expr.span()));
            // N10: an expression body is target-typed by the return type, as
            // a `return` is (`=> (.)x`, `=> .Ok(v)`).
            let ret_ty = lw.ret_ty;
            let (v, t) = if ret_ty == IrType::Void {
                None
            } else {
                lw.lower_arg_targeted(ret_ty, expr, src)
            }
            .unwrap_or_else(|| lw.expr(expr, src));
            if lw.ret_ty == IrType::Void {
                lw.ret(None);
            } else {
                let cv = lw.coerce(v, t, lw.ret_ty);
                lw.ret(Some(cv));
            }
        }
        MethodBody::None => unreachable!(),
    }
    lw.finish_ret();
    Some(lw.fb.finish())
}

/// Emit a lambda as a `$self`-leading function `$lambdaN($self, params…) -> ret`.
/// `$self` (param 0) is the function value's `target` — for a *capturing* lambda
/// it's the env pointer `[cap0 | cap1 …]` (FV-T3: the env holds ONLY captures, no
/// leading code-pointer slot), so each capture binds to `$self[i]`; the lambda's
/// own params follow (`Param(i+1)`). A *non-capturing* lambda passes an empty
/// `caps` list, so the capture loop is a no-op and `$self` (a `null` target) is
/// simply ignored — the one uniform callee ABI for all function values.
#[allow(clippy::too_many_arguments)]
fn emit_closure(
    name: &str,
    ret: IrType,
    params: &[(String, IrType)],
    caps: &[(String, IrType)],
    body: &MethodBody,
    src: &str,
    structs: &StructTable,
    // MS-T7: the module's site table — a closure body may itself contain a user
    // `new` whose site must be recorded. The lambda's own enclosing "function"
    // name is its `$lambdaN` symbol; the file name is unknown here (`""`).
    alloc_sites: &mut Vec<AllocSite>,
) -> Option<Function> {
    let body_stmt = match body {
        MethodBody::None => return None,
        other => other,
    };
    let mut ir_params: Vec<IrParam> = vec![IrParam {
        name: Some("$self".to_string()),
        ty: IrType::Ptr,
    }];
    ir_params.extend(params.iter().map(|(n, t)| IrParam {
        name: Some(n.clone()),
        ty: *t,
    }));
    let fb = FunctionBuilder::new(name.to_string(), ir_params, ret);
    let empty: HashMap<String, Vec<MethodSig>> = HashMap::new();
    // MS-T7: closure bodies have no user source file name; their `new`s (if any)
    // are named `<$lambdaN> @ :line` — best-effort, and the line is `0` because we
    // pass no per-alloc span from inside a closure body's `new` lowering yet.
    let owner = structs.lambda_owner.get(name).and_then(|o| structs.by_name.get(o)).copied();
    let mut lw = Lowerer::new(fb, ret, &empty, structs, &[], owner, "", alloc_sites);

    // Captures: bind each name to its env address `$self[i]`. The env (the
    // `target`) now holds ONLY captures — slot 0 is the first capture, not a
    // code pointer (the code pointer lives in the `Func$.code` field at the
    // producer, FV-T3). A non-capturing lambda has an empty `caps`, so this loop
    // is a no-op and `$self` (a `null` target) is never dereferenced.
    // N15: the target is the env + 1 (see the closure's construction).
    let self_env = if caps.is_empty() {
        Value::Param(0)
    } else {
        lw.fb.elem_addr(Value::Param(0), IrType::U8, Value::int(-1, IrType::I64))
    };
    let by_ref = structs.lambda_by_ref.borrow().contains(name);
    for (i, (n, t)) in caps.iter().enumerate() {
        // N14: word 0 of the env is `CLOSURE_ENV_MAGIC`.
        let addr = lw.fb.elem_addr(
            self_env.clone(),
            IrType::Ptr,
            Value::int(i as i128 + 1, IrType::I64),
        );
        // N13: a `[&]` env slot holds the enclosing local's address.
        let addr = if by_ref { lw.fb.load(addr, IrType::Ptr) } else { addr };
        // N15: a captured `this` (the body names `this` or a member).
        if n == "this" {
            lw.this_slot = Some((addr, *t));
            continue;
        }
        lw.bind(n, addr, *t, None);
    }
    // The lambda's params follow `$self` (param indices offset by 1).
    let ref_elems = structs.lambda_ref_params.borrow().get(name).cloned().unwrap_or_default();
    for (i, (n, t)) in params.iter().enumerate() {
        // N13: a `ref` param is the caller's address: bind it as the slot.
        if let Some(Some(et)) = ref_elems.get(i) {
            lw.bind(n, Value::Param((i + 1) as u32), *et, None);
            continue;
        }
        let slot = lw.fb.alloca(*t);
        lw.fb.store(slot.clone(), Value::Param((i + 1) as u32));
        lw.bind(n, slot, *t, None);
    }

    match body_stmt {
        MethodBody::Block(stmt) => lw.stmt(stmt, src),
        MethodBody::Expr(expr) => {
            lw.fb.set_cur_span(Some(expr.span()));
            // N10: an expression body is target-typed by the return type, as
            // a `return` is (`=> (.)x`, `=> .Ok(v)`).
            let ret_ty = lw.ret_ty;
            let (v, t) = if ret_ty == IrType::Void {
                None
            } else {
                lw.lower_arg_targeted(ret_ty, expr, src)
            }
            .unwrap_or_else(|| lw.expr(expr, src));
            if lw.ret_ty == IrType::Void {
                lw.ret(None);
            } else {
                let cv = lw.coerce(v, t, lw.ret_ty);
                lw.ret(Some(cv));
            }
        }
        MethodBody::None => unreachable!(),
    }
    lw.finish_ret();
    Some(lw.fb.finish())
}

/// A bound local/parameter: stack slot, slot type, and (for typed pointers)
/// the element type — see [`Lowerer::lookup_elem`].
type Binding = (Value, IrType, Option<IrType>);

struct Lowerer<'a> {
    fb: FunctionBuilder,
    ret_ty: IrType,
    /// Lexical scope stack: name → (stack-slot pointer, slot type, pointer
    /// element type). The third field is `Some` only for typed-pointer
    /// locals/params (`T*`), so `p[i]` knows the element width/stride.
    scopes: Vec<HashMap<String, Binding>>,
    /// Whether the current block already has a terminator (stop emitting).
    terminated: bool,
    /// Sibling methods (same type), for resolving bare-name calls. Each name
    /// maps to its overload set, discriminated by argument type at the call.
    methods: &'a HashMap<String, Vec<MethodSig>>,
    /// Value-struct layouts, for resolving `obj.field` and struct-typed locals.
    structs: &'a StructTable,
    /// Enclosing-loop target stack: `(continue_target, break_target,
    /// scope_allocs_depth)`. The innermost loop is last; `break`/`continue`
    /// branch to it. `scope_allocs_depth` is `scope_allocs.len()` captured at loop
    /// entry — MS-T4: a `break`/`continue` runs the cleanup of the frames between
    /// the current depth and this loop boundary before branching out, so each
    /// frame's `scope` allocs are freed exactly once on the loop-exit edge. (Loop
    /// labels aren't honoured yet — the kernel always targets the innermost loop.)
    loops: Vec<(BlockId, BlockId, usize)>,
    /// The `this` slot in an instance method / ctor / dtor: a stack slot
    /// holding the `Ref` to the instance body. `None` in static contexts.
    this_slot: Option<(Value, IrType)>,
    /// N12: a destructor's exit calls (field destructors, then the base
    /// destructor), each `f(this)`, run at every `return` and at the end of
    /// the body, before the method-scope cleanup; `dtor_exit_depth` is the
    /// `defers` depth of the body block.
    dtor_exit: Vec<String>,
    dtor_exit_depth: usize,
    /// N12: the element type a `new .[…](…)` builds: the declared local's
    /// array type while its initializer lowers, else the return type's.
    arr_target: Option<IrType>,
    ret_arr_elem: Option<IrType>,
    /// N10: the element type of the last `&place` lowered, so `var p = &s;`
    /// knows `p` points to `s`'s type.
    last_addr_elem: Option<IrType>,
    /// N14: the env of the closure the last capturing lambda built.
    last_closure_env: Option<Value>,
    /// N11: the class a target-typed `new .(…)` / `scope .(…)` constructs.
    new_target: Option<StructId>,
    /// The enclosing type being lowered (the owner of the current method/ctor/
    /// dtor), for *both* static and instance contexts — distinct from
    /// `this_slot`, which governs whether to prepend a `this`. Threaded from
    /// `lower_type_at`'s `owner_id`; read by the `Expr::Generic` call branch to
    /// resolve the owner of a bare same-class generic-method call (GM-A2).
    cur_type: Option<StructId>,
    /// Generic type-parameter env when lowering a monomorph's body (so a `T`
    /// local declaration resolves to its concrete type). Empty otherwise.
    env: TyEnv<'a>,
    /// Function-value locals/params: name → (return type, parameter types). A
    /// `function R(P)` local/param holds a `$Func` value-struct (`code` +
    /// `target`); a call `f(args)` through it loads both and emits the uniform
    /// indirect call `code(target, args…)` with this signature (FV-T3, §5.3).
    fn_sigs: HashMap<String, (IrType, Vec<IrType>)>,
    /// Names of heap-array locals (`T[] a = new T[n]`). The value is a pointer to
    /// the elements; the length is stored in the 8 bytes just *before* it, so
    /// `a[i]` reuses the typed-pointer index path and `a.Count` loads `ptr[-1]`.
    array_locals: std::collections::HashSet<String>,
    /// Per-block stacks of `defer`red statement bodies (cloned). A block runs its
    /// own in reverse on normal exit; a `return` runs every pending scope's, all
    /// in reverse (LIFO), before the `ret`. Parallel to `scopes`.
    /// Each `defer` with the `scope_allocs` (frame, count) when it was
    /// queued, so the cleanup interleaves it with `scope` frees (N12).
    defers: Vec<Vec<(Stmt, (usize, usize))>>,
    /// In-scope local (nested) functions: name → (emitted symbol, return type,
    /// parameter types). A bare call to one lowers to a direct call to its symbol.
    local_fns: HashMap<String, (String, IrType, Vec<IrType>, Value)>,
    /// N13: a local function's delegate/`function` return signature, so a
    /// `var` initialized by calling it is callable by name.
    local_fn_ret_sigs: HashMap<String, (IrType, Vec<IrType>)>,
    /// Per-block stacks of `scope`-allocated class instances: each frame is
    /// `(entry block, [ScopeAlloc, …])`. Heap allocations with the lifetime of
    /// the enclosing block. Parallel to `defers`; each block frees its own
    /// (dtor then free) on normal exit, a `return` frees every open frame, and a
    /// `break`/`continue` frees the frames between the current depth and the loop
    /// boundary (MS-T4). An alloc that dominates the frame exit (top-level in the
    /// frame's entry block) is recorded as `ScopeAlloc::Direct` (freed directly);
    /// one that does not dominate (inside an `if`/nested) is recorded as
    /// `ScopeAlloc::Slot` — an entry-block null-init slot freed only when
    /// non-null. Each alloc is in EXACTLY one variant, so it is freed exactly once
    /// on every exit edge (R9: only the slot ptr and loaded-ptr-or-null cross
    /// blocks). `lower_delete` de-registers an explicitly-`delete`d scope binding
    /// so the frame does not free it again.
    scope_allocs: Vec<(BlockId, Vec<ScopeAlloc>)>,
    /// Locals/params whose declared type is an int-backed `enum`: name → enum
    /// name. Int-backed enums lower to `int32`, losing their identity, so this
    /// recovers it — letting a bare `.Case` pattern in `switch (x)` resolve
    /// against `x`'s enum (the scrutinee determines the enum, as Beef requires).
    enum_locals: HashMap<String, String>,
    /// N15: locals of type `Event<D>`, with `D`'s signature.
    event_locals: HashMap<String, (IrType, Vec<IrType>)>,
    /// N13: per argument, the int-backed enum its parameter declares (set
    /// just before `finish_args`, which takes it).
    arg_enum_hints: Vec<Option<String>>,
    /// N9: locals whose type names int-backed enums among its generic
    /// arguments (`Result<int32, MyErr> r`) → those enums.
    enum_arg_locals: HashMap<String, Vec<String>>,
    /// N9: payload bindings (`case .Err(let e)`) → the candidate enums of the
    /// scrutinee's generic arguments; a bare `.Case` compared with `e`
    /// resolves when exactly one candidate has that case.
    payload_cands: HashMap<String, Vec<String>>,
    /// N9: the candidates of the `switch` scrutinee being lowered.
    scrut_cands: Vec<String>,
    /// N8: the int-backed enum the method returns (`None` otherwise), so a bare
    /// `return .Case;` resolves against it rather than by unique case name.
    ret_enum: Option<String>,
    /// N9: the int-backed enums among the return type's generic arguments
    /// (`Result<bool, FileError>` → `[FileError]`).
    ret_arg_enums: Vec<String>,
    /// N9: set while lowering a `return` value: the enums a bare `.Case`
    /// payload argument (`return .Err(.Unknown)`) may name.
    payload_hint_cands: Vec<String>,
    /// FV-T7: the *inner* `(ret, ptys)` of the method's `function R(P)` return
    /// type, `None` for a non-function return. `ret_ty` only carries the erased
    /// `$Func` value-struct; this preserves the signature so a lambda written
    /// directly in a `return` position (`return x => x + n;`) target-types its
    /// untyped params from the declared return sig (recorded into
    /// `inline_lambda_sigs` so the emit pass binds the lambda body's params).
    ret_fn_sig: Option<(IrType, Vec<IrType>)>,
    /// CB-T3: `Some(owner_id)` when lowering a `[Comptime, EmitGenerator]`
    /// generator body, else `None`. When set, a `Compiler.EmitTypeBody(text)`
    /// call in this body is rewritten to the host emit shim
    /// `__newbf_ct_emit(<owner_id as i32 literal>, text.Ptr, text.Len)` instead
    /// of being lowered as an ordinary method call — so when CB-T4 JIT-runs the
    /// generator the emitted text lands in the comptime sink keyed by the owner.
    emit_owner: Option<StructId>,
    /// MX-T3: the active mixin splices (mixins.md §3.3/§3.6). Empty outside any
    /// `Name!(…)` expansion; `expand_mixin` pushes a [`MixinFrame`] for the
    /// duration of each splice and (R5) truncates back to the pre-splice length
    /// UNCONDITIONALLY afterwards, so a body that escaped via `return`/`break`
    /// never desyncs the stack. Its length is the recursion depth the guard
    /// bounds by `MIXIN_MAX_DEPTH`. Reset empty per method in `Lowerer::new`.
    mixin_stack: Vec<MixinFrame>,
    /// MS-T7: the source file name of the body being lowered, for the
    /// heap-allocation site table (`<function> @ file:line`). `""` when unknown
    /// (compiler-synthesized bodies). The function name comes from `self.fb`.
    file_name: String,
    /// MS-T7: the module's heap-allocation site table. `heap_alloc` records one
    /// [`AllocSite`] per `new`/array/closure allocation and passes its INDEX as
    /// the `site_id` (the third `newbf_alloc` arg). Borrowed mutably from the
    /// [`Module`] under construction so each site gets a module-global, stable id.
    alloc_sites: &'a mut Vec<AllocSite>,
}

impl<'a> Lowerer<'a> {
    fn new(
        fb: FunctionBuilder,
        ret_ty: IrType,
        methods: &'a HashMap<String, Vec<MethodSig>>,
        structs: &'a StructTable,
        env: TyEnv<'a>,
        cur_type: Option<StructId>,
        // MS-T7: the source file name (for the alloc-site table; `""` if unknown)
        // and the module's site table (mutably borrowed so `heap_alloc` records
        // each site with a module-global, stable `site_id`).
        file_name: &str,
        alloc_sites: &'a mut Vec<AllocSite>,
    ) -> Self {
        Self {
            fb,
            ret_ty,
            scopes: vec![HashMap::new()],
            terminated: false,
            methods,
            structs,
            loops: Vec::new(),
            this_slot: None,
            dtor_exit: Vec::new(),
            dtor_exit_depth: 0,
            arr_target: None,
            ret_arr_elem: None,
            last_addr_elem: None,
            last_closure_env: None,
            new_target: None,
            cur_type,
            env,
            fn_sigs: HashMap::new(),
            array_locals: std::collections::HashSet::new(),
            defers: vec![Vec::new()],
            local_fns: HashMap::new(),
            local_fn_ret_sigs: HashMap::new(),
            scope_allocs: vec![(BlockId(0), Vec::new())],
            enum_locals: HashMap::new(),
            event_locals: HashMap::new(),
            arg_enum_hints: Vec::new(),
            enum_arg_locals: HashMap::new(),
            payload_cands: HashMap::new(),
            scrut_cands: Vec::new(),
            ret_enum: None,
            ret_arg_enums: Vec::new(),
            payload_hint_cands: Vec::new(),
            ret_fn_sig: None,
            emit_owner: None,
            // MX-T3: no splice is active at method entry — each `Name!(…)`
            // expansion pushes/truncates this; it must start empty so no frame
            // leaks across methods (mixins.md §4 "reset empty in `Lowerer::new`").
            mixin_stack: Vec::new(),
            file_name: file_name.to_string(),
            alloc_sites,
        }
    }

    /// Emit the dtor+free for one tracked `scope` allocation. A `Direct` entry
    /// (it dominates this exit) frees its value unconditionally; a `Slot` entry
    /// (it may not have run) loads the entry-block slot and frees only when
    /// non-null — `if (ptr != null) { emit_destroy(ptr) }` — so the not-taken
    /// path neither leaks nor double-frees (R9: the loaded ptr-or-null is the only
    /// cross-block value, the original `new` SSA value never crosses a block).
    fn free_scope_alloc(&mut self, a: &ScopeAlloc) {
        match a {
            ScopeAlloc::Direct { val, id, .. } => self.emit_destroy(val.clone(), *id),
            ScopeAlloc::Slot { slot, id, .. } => {
                let id = *id;
                let ptr = self.fb.load(slot.clone(), IrType::Ptr);
                let is_set = self.fb.cmp(CmpPred::Ne, ptr.clone(), Value::Const(Const::Null));
                let free_b = self.fb.create_block("scope.free");
                let join_b = self.fb.create_block("scope.join");
                self.fb.cond_br(is_set, free_b, join_b);
                self.fb.switch_to(free_b);
                if is_interface(self.structs, id) {
                    // N3/N4: an interface-typed owned slot (the heap enumerator
                    // an `IEnumerable<T>` foreach obtained) runs its real
                    // destructor through its ClassVData, like `lower_delete`.
                    self.emit_destroy_dynamic(ptr);
                } else {
                    self.emit_destroy(ptr, id);
                }
                self.fb.br(join_b);
                self.fb.switch_to(join_b);
            }
            // IT-T1: emit the enumerator `Dispose()` call. `this_ptr` is the
            // address-as-`this` (the `e_slot` alloca for a value struct; a slot
            // holding the heap body for a `Ref`, loaded here when `via_load`).
            // A direct, non-virtual call — like the auto-getter / Count/Get
            // precedent — so no SSA value crosses a block edge (R13).
            ScopeAlloc::DisposeHook {
                this_ptr,
                full_name,
                via_load,
            } => {
                let full_name = full_name.clone();
                let this_v = if *via_load {
                    self.fb.load(this_ptr.clone(), IrType::Ptr)
                } else {
                    this_ptr.clone()
                };
                self.fb.call(full_name, vec![this_v], IrType::Void);
            }
            ScopeAlloc::RawSlot { slot, .. } => {
                let ptr = self.fb.load(slot.clone(), IrType::Ptr);
                let is_set = self.fb.cmp(CmpPred::Ne, ptr.clone(), Value::Const(Const::Null));
                let free_b = self.fb.create_block("scope.envfree");
                let join_b = self.fb.create_block("scope.envjoin");
                self.fb.cond_br(is_set, free_b, join_b);
                self.fb.switch_to(free_b);
                self.fb.call("newbf_free", vec![ptr], IrType::Void);
                self.fb.br(join_b);
                self.fb.switch_to(join_b);
            }
            ScopeAlloc::StructDtor { addr, id } => {
                if let Some(d) = self.structs.dtor_of(*id) {
                    self.fb.call(d, vec![addr.clone()], IrType::Void);
                }
                emit_field_dtors(&mut self.fb, self.structs, addr.clone(), *id, 0);
            }
        }
    }

    /// Free the current block's `scope`-allocated instances (dtor + free), in
    /// reverse allocation order. Called on a block's normal fall-through exit.
    fn free_scope_top(&mut self) {
        if let Some((_, frame)) = self.scope_allocs.last() {
            let allocs: Vec<ScopeAlloc> = frame.iter().rev().cloned().collect();
            for a in &allocs {
                self.free_scope_alloc(a);
            }
        }
    }

    /// Free the `scope`-allocated instances of every frame from the top down to
    /// (but **not** including) `depth` — innermost first, reverse within each.
    /// MS-T4: `break`/`continue` call this with the loop's entry depth so only
    /// the frames being exited are cleaned up, exactly once, before the `br`.
    fn free_scopes_down_to(&mut self, depth: usize) {
        let allocs: Vec<ScopeAlloc> = self.scope_allocs[depth..]
            .iter()
            .rev()
            .flat_map(|(_, frame)| frame.iter().rev().cloned())
            .collect();
        for a in &allocs {
            self.free_scope_alloc(a);
        }
    }

    fn bind(&mut self, name: &str, slot: Value, ty: IrType, elem: Option<IrType>) {
        self.scopes
            .last_mut()
            .unwrap()
            .insert(name.to_string(), (slot, ty, elem));
    }

    /// If `ty` names an int-backed `enum`, remember that `name` has that enum
    /// type — so a bare `.Case` pattern in `switch (name)` can resolve against it.
    fn note_enum_local(&mut self, name: &str, ty: &AstType, src: &str) {
        match event_inner_ty(ty, src).and_then(|d| delegate_sig_of(d, src, self.structs, self.env)) {
            Some(sig) => {
                self.event_locals.insert(name.to_string(), sig);
            }
            None => {
                self.event_locals.remove(name);
            }
        }
        if let AstType::Path { segments, .. } = ty
            && let Some(seg) = segments.last()
        {
            let en = seg.name.text(src);
            if self.structs.enums.contains_key(en) {
                self.enum_locals.insert(name.to_string(), en.to_string());
            }
        }
        let args = ty_arg_enums(ty, src, self.structs);
        if args.is_empty() {
            self.enum_arg_locals.remove(name);
        } else {
            self.enum_arg_locals.insert(name.to_string(), args);
        }
    }

    /// N9: the int-backed enums among the generic arguments of `e`'s type,
    /// where the source says so: a local declared (or `var`-initialized) with
    /// such a type, or a call to a method declared to return one.
    fn arg_enums_of_expr(&self, e: &Expr, src: &str) -> Vec<String> {
        let get = |k: &str| self.structs.member_arg_enums.get(k).cloned().flatten();
        match strip_parens(e) {
            Expr::Ident(s) => {
                let n = s.text(src);
                if self.lookup(n).is_some() {
                    self.enum_arg_locals.get(n).cloned().unwrap_or_default()
                } else {
                    get(n).unwrap_or_default()
                }
            }
            Expr::Call { callee, .. } => match strip_parens(callee) {
                Expr::Ident(n) => self
                    .cur_type_simple_name()
                    .and_then(|o| get(&format!("{o}.{}", n.text(src))))
                    .or_else(|| get(n.text(src)))
                    .unwrap_or_default(),
                Expr::Member { base, name: n, .. } => {
                    let owner = match strip_parens(base) {
                        Expr::Ident(b) if self.lookup(b.text(src)).is_none() => Some(b.text(src).to_string()),
                        _ => None,
                    };
                    owner
                        .and_then(|o| get(&format!("{o}.{}", n.text(src))))
                        .or_else(|| get(n.text(src)))
                        .unwrap_or_default()
                }
                _ => Vec::new(),
            },
            _ => Vec::new(),
        }
    }

    /// N9: the enum a bare `.Case` (`dot`) means when compared with `other`:
    /// `other`'s own enum, else the unique payload-binding candidate that has
    /// the case.
    fn enum_hint_for(&self, other: &Expr, dot: &Expr, src: &str) -> Option<String> {
        if let Some(e) = self.enum_of_expr(other, src) {
            return Some(e);
        }
        let Expr::DotIdent { name, .. } = strip_parens(dot) else { return None };
        let Expr::Ident(o) = strip_parens(other) else { return None };
        let cands = self.payload_cands.get(o.text(src))?;
        let mut it = cands
            .iter()
            .filter(|c| self.structs.enums.get(*c).is_some_and(|m| m.contains_key(name.text(src))));
        let first = it.next()?;
        if it.next().is_some() { None } else { Some(first.clone()) }
    }

    fn lookup(&self, name: &str) -> Option<(Value, IrType)> {
        self.scopes
            .iter()
            .rev()
            .find_map(|s| s.get(name))
            .map(|(slot, ty, _)| (slot.clone(), *ty))
    }

    /// N4 — Beef's bare-name rule for a name that is not a local or param:
    /// an instance field of `this` (the enclosing type's flattened field list
    /// already carries every base-class field), then a `static` field of the
    /// enclosing type or one of its bases. Locals/params always win (the caller
    /// asks only after `lookup` failed; re-checked here for the other callers).
    fn bare_member(&self, name: &str) -> Option<BareName> {
        if self.lookup(name).is_some() {
            return None;
        }
        let this_ok = match &self.this_slot {
            Some((_, IrType::Ref(id))) => !matches!(self.structs.kinds[id.0 as usize], StructKind::Interface),
            Some(_) => true,
            None => false,
        };
        let mut cur = self.cur_type;
        while let Some(id) = cur {
            let i = id.0 as usize;
            if this_ok && self.structs.defs[i].fields.iter().any(|f| f.name == name) {
                return Some(BareName::Field);
            }
            if this_ok
                && [format!("get_{name}"), format!("set_{name}")].iter().any(|acc| {
                    self.structs.methods[i]
                        .get(acc)
                        .is_some_and(|c| c.iter().any(|m| m.is_instance))
                })
            {
                return Some(BareName::Property);
            }
            let sym = format!("{}{}", self.structs.prefixes[i], name);
            if let Some(&ty) = self.structs.statics.get(&sym) {
                return Some(BareName::Static(sym, ty));
            }
            cur = self.structs.bases[i];
        }
        // Then a static of an enclosing (outer) type: `Outer.Inner.` → `Outer.`.
        if let Some(id) = self.cur_type {
            let mut prefix = self.structs.prefixes[id.0 as usize].as_str();
            while let Some(cut) = prefix.trim_end_matches('.').rfind('.') {
                prefix = &prefix[..=cut];
                let sym = format!("{prefix}{name}");
                if let Some(&ty) = self.structs.statics.get(&sym) {
                    return Some(BareName::Static(sym, ty));
                }
            }
        }
        None
    }

    /// N4: whether a bare call `name(..)` names an instance method of the
    /// enclosing class (or a base) and has no `this`-less same-type candidate —
    /// i.e. it means `this.name(..)`.
    fn bare_instance_method(&self, name: &str) -> bool {
        if self.lookup(name).is_some() || self.local_fns.contains_key(name) {
            return false;
        }
        let Some((_, IrType::Ref(_) | IrType::Struct(_) | IrType::Ptr)) = &self.this_slot else {
            return false;
        };
        if let Some((_, IrType::Ref(id))) = &self.this_slot
            && matches!(self.structs.kinds[id.0 as usize], StructKind::Interface)
        {
            return false;
        }
        if self
            .methods
            .get(name)
            .is_some_and(|c| c.iter().any(|m| !m.is_instance))
        {
            return false;
        }
        let mut cur = self.cur_type;
        while let Some(id) = cur {
            let i = id.0 as usize;
            if self.structs.methods[i]
                .get(name)
                .is_some_and(|c| c.iter().any(|m| m.is_instance))
            {
                return true;
            }
            cur = self.structs.bases[i];
        }
        false
    }

    /// N8: a lowering diagnostic at `s`'s line (`file:line: error: msg (in fn)`).
    fn diag_at(&self, s: Span, src: &str, msg: &str) {
        let line = src.get(..s.lo as usize).map_or(0, |p| p.matches('\n').count() + 1);
        let msg = format!(
            "{}:{line}: error: {msg} (in `{}`)",
            self.file_name,
            self.fb.name()
        );
        LOWER_DIAGS.with(|d| d.borrow_mut().push(msg));
    }

    /// N8: the int-backed enum an AST type names (`None` for anything else).
    fn enum_name_of_ty(&self, t: &AstType, src: &str) -> Option<String> {
        if let AstType::Path { segments, .. } = t
            && let Some(seg) = segments.last()
            && seg.args.is_empty()
            && self.structs.enums.contains_key(seg.name.text(src))
        {
            return Some(seg.name.text(src).to_string());
        }
        None
    }

    /// N8: the int-backed enum an expression's value has, where the source
    /// says so: a local/param declared with that enum type, or a qualified
    /// `Enum.Case`. (Int-backed enums lower to `int32`, so the IR type alone
    /// can't tell.) `None` when unknown — the caller then falls back to the
    /// unique-case-name search.
    fn enum_of_expr(&self, e: &Expr, src: &str) -> Option<String> {
        match strip_parens(e) {
            Expr::Ident(s) => {
                let n = s.text(src);
                if self.lookup(n).is_some() {
                    self.enum_locals.get(n).cloned()
                } else {
                    self.structs.member_enums.get(n).cloned().flatten()
                }
            }
            Expr::Call { callee, .. } if let Some((en, w)) = enum_intrinsic_call(callee, src, self.structs) => {
                (w != "GetCount").then_some(en)
            }
            Expr::Call { callee, .. } => match strip_parens(callee) {
                // A bare call: the enclosing type's method first.
                Expr::Ident(n) => self.member_enum_in(self.cur_type_simple_name(), n.text(src)),
                // `Type.M()`: that type's method; `x.M()`: by name.
                Expr::Member { base, name: n, .. } => {
                    let owner = match strip_parens(base) {
                        Expr::Ident(b) if self.lookup(b.text(src)).is_none() => {
                            Some(b.text(src).to_string())
                        }
                        _ => None,
                    };
                    self.member_enum_in(owner, n.text(src))
                }
                _ => None,
            },
            Expr::Member { base, name, .. } => match &**base {
                Expr::Ident(b)
                    if self
                        .structs
                        .enums
                        .get(b.text(src))
                        .is_some_and(|c| c.contains_key(name.text(src))) =>
                {
                    Some(b.text(src).to_string())
                }
                _ => self.structs.member_enums.get(name.text(src)).cloned().flatten(),
            },
            _ => None,
        }
    }

    /// N8: `M(args)` / `T.M(args)` / `x.M(args)` naming a generic method with
    /// no ordinary method of that name in reach: infer its type arguments from
    /// `args` and call that monomorph. Not inferable (or no monomorph) is a
    /// diagnostic asking for explicit type arguments — never a dangling call.
    fn try_inferred_generic_call(
        &mut self,
        callee: &Expr,
        args: &[Expr],
        src: &str,
    ) -> Option<(Value, IrType)> {
        let name = generic_callee_name(callee, src)?;
        if !self.structs.gen_shapes.contains_key(name) {
            return None;
        }
        let plain = |id: StructId| -> bool {
            let mut cur = Some(id);
            while let Some(c) = cur {
                if self.structs.methods[c.0 as usize].contains_key(name) {
                    return true;
                }
                cur = self.structs.bases[c.0 as usize];
            }
            false
        };
        match callee {
            Expr::Ident(s) => {
                if self.lookup(s.text(src)).is_some()
                    || self.methods.contains_key(name)
                    || self.local_fns.contains_key(name)
                    || self.fn_sigs.contains_key(name)
                {
                    return None;
                }
            }
            Expr::Member { base, .. } => {
                let owner = qualified_gen_owner(base, src, self.structs).or_else(|| {
                    let lookup = |n: &str| self.lookup(n).map(|(_, ty)| ty);
                    instance_recv_owner(base, src, &lookup, self.cur_type, self.env, self.structs)
                });
                match owner {
                    Some(o) if !plain(o) => {}
                    _ => return None,
                }
            }
            _ => return None,
        }
        let inferred = {
            let this_ty = self.this_slot.as_ref().map(|(_, t)| *t).filter(|t| matches!(t, IrType::Ref(_)));
            let lookup = |n: &str| {
                if n == "this" {
                    return this_ty;
                }
                self.lookup(n).map(|(_, ty)| ty)
            };
            infer_targs(name, args, src, self.structs, self.env, &lookup)
        };
        if let Some(tys) = inferred
            && let Some(r) = self.lower_generic_call_tys(callee, name, &tys, args, src)
        {
            return Some(r);
        }
        let sp = match callee {
            Expr::Member { name: n, .. } => *n,
            other => other.span(),
        };
        self.diag_at(
            sp,
            src,
            &format!(
                "cannot infer the type arguments of generic method `{name}` from these arguments; write them explicitly (`{name}<…>(…)`)"
            ),
        );
        Some((undef(IrType::I64), IrType::I64))
    }

    /// N8: the enclosing type's simple (last-segment) name.
    fn cur_type_simple_name(&self) -> Option<String> {
        let id = self.cur_type?;
        let n = &self.structs.defs[id.0 as usize].name;
        Some(n.rsplit('.').next().unwrap_or(n).to_string())
    }

    /// N8: the int-backed enum type of member `name` — of `owner` when given
    /// and known, else of every same-named member (when they agree).
    fn member_enum_in(&self, owner: Option<String>, name: &str) -> Option<String> {
        if let Some(o) = owner
            && let Some(e) = self.structs.member_enums.get(&format!("{o}.{name}"))
        {
            return e.clone();
        }
        self.structs.member_enums.get(name).cloned().flatten()
    }

    /// N8: lower `e`, resolving a bare `.Case` against the int-backed enum
    /// `hint` (a return type, a declared local, the other `==` operand) first.
    /// Anything else — or a case `hint` lacks — lowers as an ordinary
    /// expression (whose `DotIdent` arm searches by unique case name).
    fn expr_enum_hinted(&mut self, e: &Expr, hint: Option<&str>, src: &str) -> (Value, IrType) {
        if let Expr::DotIdent { name, .. } = strip_parens(e)
            && let Some(en) = hint
            && let Some(&v) = self.structs.enums.get(en).and_then(|c| c.get(name.text(src)))
        {
            return (Value::int(v as i128, IrType::I32), IrType::I32);
        }
        // N14: `.B | .C` (and `&`, `^`, `~`) against the hinted enum.
        if let Some(en) = hint
            && self.structs.enums.contains_key(en)
        {
            match strip_parens(e) {
                Expr::Binary { op: op @ (AstBin::BitOr | AstBin::BitAnd | AstBin::BitXor), lhs, rhs, .. } => {
                    let (l, lt) = self.expr_enum_hinted(lhs, hint, src);
                    let (r, rt) = self.expr_enum_hinted(rhs, hint, src);
                    let l = self.coerce(l, lt, I32);
                    let r = self.coerce(r, rt, I32);
                    let iop = match op {
                        AstBin::BitOr => IrBin::Or,
                        AstBin::BitAnd => IrBin::And,
                        _ => IrBin::Xor,
                    };
                    return (self.fb.bin(iop, l, r, I32), I32);
                }
                _ => {}
            }
        }
        self.expr(e, src)
    }

    /// N8: a bare `.Case` with no known target enum: the one enum (int-backed
    /// or payload) that has a case of that name. Several (or none) is a
    /// diagnostic naming them — never a silent `undef`.
    fn dot_case_by_name(&mut self, name: Span, src: &str) -> (Value, IrType) {
        let case = name.text(src);
        if let Some(r) = self.try_enum_construct_dot(case, &[], src) {
            return r;
        }
        let mut owners: Vec<&str> = self
            .structs
            .enums
            .iter()
            .filter(|(_, c)| c.contains_key(case))
            .map(|(n, _)| n.as_str())
            .collect();
        let payload_owners = self
            .structs
            .enum_cases
            .values()
            .filter(|cs| cs.iter().any(|(n, _, _)| n == case))
            .count();
        if owners.len() == 1 && payload_owners == 0 {
            let v = self.structs.enums[owners[0]][case];
            return (Value::int(v as i128, IrType::I32), IrType::I32);
        }
        owners.sort();
        let msg = if owners.is_empty() && payload_owners == 0 {
            format!("no enum has a case named `.{case}`")
        } else {
            format!(
                "`.{case}` is ambiguous here{}; write it qualified (`Enum.{case}`)",
                if owners.len() > 1 {
                    format!(" (a case of {})", owners.join(", "))
                } else {
                    String::new()
                }
            )
        };
        self.diag_at(name, src, &msg);
        (undef(IrType::I64), IrType::I64)
    }

    /// N4: a bare value name that resolves to nothing is a compile-time
    /// diagnostic (it used to lower silently to `undef`). `default` (a prefix
    /// keyword parsed as an identifier) and `?` (the uninitialized-value
    /// marker, `T x = ?;`) are exempt.
    fn unresolved_name(&mut self, s: Span, src: &str) {
        let name = s.text(src);
        if matches!(name, "default" | "?") || self.names_a_type(name) {
            return;
        }
        let line = src.get(..s.lo as usize).map_or(0, |p| p.matches('\n').count() + 1);
        let msg = format!(
            "{}:{line}: error: the name `{name}` does not exist in the current context (in `{}`)",
            self.file_name,
            self.fb.name()
        );
        LOWER_DIAGS.with(|d| d.borrow_mut().push(msg));
    }

    /// N4/DE: the delegate signature of `target` when it names an `event` field
    /// (`obj.N`, `this.N`, or a bare `N` inside the type), walking the declaring
    /// type's bases (a derived class's flattened layout carries base events).
    fn event_sig(&self, target: &Expr, src: &str) -> Option<(IrType, Vec<IrType>)> {
        if let Expr::Ident(s) = target
            && let Some(sig) = self.event_locals.get(s.text(src))
            && self.lookup(s.text(src)).is_some()
        {
            return Some(sig.clone());
        }
        if self.structs.events.is_empty() {
            return None;
        }
        let (owner, name) = match target {
            Expr::Paren { inner, .. } => return self.event_sig(inner, src),
            Expr::Member {
                base,
                name,
                conditional: false,
                ..
            } => (self.expr_struct_id(base, src)?, name.text(src)),
            Expr::Ident(s) if matches!(self.bare_member(s.text(src)), Some(BareName::Field)) => {
                (self.expr_struct_id(&Expr::This(*s), src)?, s.text(src))
            }
            _ => return None,
        };
        let mut cur = Some(owner);
        while let Some(id) = cur {
            if let Some(sig) = self.structs.events.get(&(id, name.to_string())) {
                return Some(sig.clone());
            }
            cur = self.structs.bases[id.0 as usize];
        }
        None
    }

    /// N4/DE-T3/T3b: `e += f` → `Multicast.Add(&e, f)`, `e -= f` →
    /// `Multicast.Remove(&e, f)`. `f` (a lambda, a method reference, a
    /// delegate-typed value) is coerced to `$Func`; a lambda is target-typed by
    /// the event's delegate signature. The value of the expression is `f`.
    fn lower_event_subscribe(
        &mut self,
        op: AssignOp,
        target: &Expr,
        value: &Expr,
        sig: (IrType, Vec<IrType>),
        src: &str,
    ) -> (Value, IrType) {
        let func = IrType::Struct(self.structs.func_struct);
        self.record_inline_lambda_sigs(&[Some(sig)], std::slice::from_ref(value));
        let (rv, rt) = self
            .lower_arg_targeted(func, value, src)
            .unwrap_or_else(|| self.expr(value, src));
        let fv = self.coerce(rv, rt, func);
        let Some((slot, _)) = self.lvalue(target, src) else {
            return (fv, func);
        };
        let sym = if matches!(op, AssignOp::Add) {
            "Multicast.Add"
        } else {
            "Multicast.Remove"
        };
        self.fb.call(sym, vec![slot, fv.clone()], IrType::Void);
        (fv, func)
    }

    /// N4/DE-T3a: invoke-all. When `callee` names an `event` field (`e.N`, a
    /// bare `N`, or `X.Invoke` with `X` an event), evaluate the args ONCE
    /// (coerced to the delegate's params), then call every subscriber in
    /// subscription order through the uniform `code(target, args…)` shape. The
    /// buffer and count are re-read each step (a handler may subscribe). The
    /// result is the delegate return type's zero (v1: events are `void`).
    fn try_lower_event_invoke(
        &mut self,
        callee: &Expr,
        args: &[Expr],
        src: &str,
    ) -> Option<(Value, IrType)> {
        if self.structs.events.is_empty() && self.event_locals.is_empty() {
            return None;
        }
        // N15: `e.Dispose()` of an event frees its subscribers' closures and
        // its buffer.
        if let Expr::Member { base, name, .. } = callee
            && name.text(src) == "Dispose"
            && args.is_empty()
            && self.event_sig(base, src).is_some()
        {
            let (slot, _) = self.lvalue(base, src)?;
            self.fb.call("Multicast.Dispose", vec![slot], IrType::Void);
            return Some((Value::Const(Const::Undef(IrType::Void)), IrType::Void));
        }
        let (place, (ret, ptys)) = match callee {
            Expr::Member { base, name, .. } if name.text(src) == "Invoke" => {
                match self.event_sig(base, src) {
                    Some(sig) => (&**base, sig),
                    None => (callee, self.event_sig(callee, src)?),
                }
            }
            _ => (callee, self.event_sig(callee, src)?),
        };
        let (mid, [fi, fc, _]) = multicast_layout(self.structs)?;
        let fid = self.structs.func_struct;
        let func = IrType::Struct(fid);
        let mut argv: Vec<Value> = Vec::with_capacity(args.len());
        for (i, a) in args.iter().enumerate() {
            let (v, t) = self.arg_value(a, src);
            let pt = ptys.get(i).copied().unwrap_or(t);
            argv.push(self.coerce(v, t, pt));
        }
        let (slot, _) = self.lvalue(place, src)?;
        let i_slot = self.fb.alloca(IrType::I64);
        self.fb.store(i_slot.clone(), Value::int(0, IrType::I64));
        let head = self.fb.create_block("ev.head");
        let body = self.fb.create_block("ev.body");
        let exit = self.fb.create_block("ev.exit");
        self.fb.br(head);
        self.fb.switch_to(head);
        let iv = self.fb.load(i_slot.clone(), IrType::I64);
        let pc = self.fb.field_addr(slot.clone(), mid, fc);
        let n = self.fb.load(pc, IrType::I64);
        let more = self.fb.cmp(CmpPred::Slt, iv.clone(), n);
        self.fb.cond_br(more, body, exit);
        self.fb.switch_to(body);
        let pi = self.fb.field_addr(slot, mid, fi);
        let items = self.fb.load(pi, IrType::Ptr);
        let entry = self.fb.elem_addr(items, func, iv.clone());
        let ca = self.fb.field_addr(entry.clone(), fid, 0);
        let code = self.fb.load(ca, IrType::Ptr);
        let ta = self.fb.field_addr(entry, fid, 1);
        let target = self.fb.load(ta, IrType::Ptr);
        let mut call_args = vec![target];
        call_args.extend(argv);
        // R-DE1: an arity drift is verify-clean (LLVM types the indirect call
        // from its args) — assert it here, as the single-target path does.
        debug_assert_eq!(call_args.len(), ptys.len() + 1, "event invoke arity drift");
        self.fb.call_indirect(code, call_args, ret);
        let inext = self.fb.bin(IrBin::Add, iv, Value::int(1, IrType::I64), IrType::I64);
        self.fb.store(i_slot, inext);
        self.fb.br(head);
        self.fb.switch_to(exit);
        if ret == IrType::Void {
            Some((Value::Const(Const::Undef(IrType::Void)), IrType::Void))
        } else {
            Some((zero_of(ret), ret))
        }
    }

    /// Whether a bare name names a type (registered, a generic template via its
    /// monos, an enum, a generic param in scope) rather than a value — such a
    /// name reaching a value position is a type-qualified form some branch did
    /// not claim (`Type.Method` as a method reference, …), not an unknown name.
    fn names_a_type(&self, name: &str) -> bool {
        self.structs.by_name.contains_key(name)
            || self.structs.enums.contains_key(name)
            || self.structs.payload_enums.contains_key(name)
            || self.structs.mixins.contains_key(name)
            || self.env.iter().any(|(n, _)| n.as_str() == name)
            || self.structs.by_name.keys().any(|k| {
                k.strip_prefix(name)
                    .is_some_and(|r| r.starts_with('$') || r.starts_with('.'))
            })
            || matches!(name, "void" | "bool" | "int" | "int64" | "intptr" | "int8" | "int16" | "int32" | "uint" | "uint64" | "uintptr" | "uint8" | "char8" | "uint16" | "char16" | "uint32" | "char32" | "float" | "double" | "String" | "Object")
    }

    /// The element type recorded for a pointer local/param — for `p[i]`.
    fn lookup_elem(&self, name: &str) -> Option<IrType> {
        self.scopes
            .iter()
            .rev()
            .find_map(|s| s.get(name))
            .and_then(|(_, _, elem)| *elem)
    }

    fn switch(&mut self, b: BlockId) {
        self.fb.switch_to(b);
        self.terminated = false;
    }

    fn ret(&mut self, v: Option<Value>) {
        self.fb.ret(v);
        self.terminated = true;
    }

    /// Ensure the current (fall-through) block has a terminator.
    /// N12: run a destructor's exit calls (see `dtor_exit`).
    fn emit_dtor_exit(&mut self) {
        for f in self.dtor_exit.clone() {
            self.fb.call(f, vec![Value::Param(0)], IrType::Void);
        }
    }

    fn finish_ret(&mut self) {
        if !self.terminated {
            let v = if self.ret_ty == IrType::Void {
                None
            } else {
                Some(zero_of(self.ret_ty))
            };
            self.fb.ret(v);
        }
    }

    // ── statements ────────────────────────────────────────────────────────

    fn stmt(&mut self, s: &Stmt, src: &str) {
        if self.terminated {
            return;
        }
        // N10: every instruction this statement emits carries its span, so the
        // undef lint (and any later diagnostic) can name the source line.
        if !matches!(s, Stmt::Block { .. }) {
            self.fb.set_cur_span(Some(s.span()));
        }
        match s {
            Stmt::Block { stmts, .. } => {
                self.scopes.push(HashMap::new());
                self.defers.push(Vec::new());
                self.scope_allocs.push((self.fb.current_block(), Vec::new()));
                for st in stmts {
                    self.stmt(st, src);
                    if self.terminated {
                        break;
                    }
                }
                // Normal exit (fall-through): run this block's `defer`s in reverse,
                // then free its `scope` allocations. If a `return`/`break` already
                // terminated the block, it ran its own cleanup, so skip here.
                if !self.terminated {
                    if self.defers.len() == self.dtor_exit_depth {
                        self.emit_dtor_exit();
                    }
                    let defs = self.defers.last().cloned().unwrap_or_default();
                    let from = self.scope_allocs.len().saturating_sub(1);
                    self.run_cleanups(defs, from, src);
                }
                self.scope_allocs.pop();
                self.defers.pop();
                self.scopes.pop();
            }
            Stmt::Expr { expr, .. } => {
                // MX-T3: a STATEMENT-context mixin call `Name!(args);` splices in
                // statement position (mixins.md §3.5) — its body's statements run
                // for effect (e.g. `mixin_stmt_basic` mutating a caller local) and
                // any trailing yielded value is DISCARDED. We pass a `Void` target
                // so `expand_mixin` takes the no-value (`want_value = false`) path;
                // a declined shape returns `None` and falls through to the ordinary
                // expression lowering (the synthetic-`Call` fallback). All other
                // expressions lower as before.
                if let Expr::MixinCall {
                    callee,
                    type_args,
                    args,
                    ..
                } = expr
                    && self
                        .expand_mixin(callee, type_args, args, Some(IrType::Void), false, src)
                        .is_some()
                {
                    // Expanded in statement position; nothing more to do.
                } else {
                    self.expr(expr, src);
                }
            }
            Stmt::Empty(_) => {}
            // A multi-declarator group `int a = 1, b = 2;` — lower each in the
            // *current* scope (it's scope-transparent, unlike a block).
            Stmt::Locals { decls, .. } => {
                for d in decls {
                    self.stmt(d, src);
                    if self.terminated {
                        break;
                    }
                }
            }
            Stmt::Local { ty, name, init, .. } => {
                // N14: `ref T x = ref place;` binds `x` to the place's address
                // (no copy): reads and writes go through to `place`.
                if let Some(Expr::Prefix { kw: PrefixKw::Ref, operand, .. }) = init
                    && let Some((addr, pty)) = self.lvalue(operand, src)
                {
                    let ety = ty.as_ref().map(|t| lower_value_ty(t, src, self.structs, self.env)).unwrap_or(pty);
                    let elem = ty.as_ref().and_then(|t| pointer_elem_env(t, src, self.structs, self.env));
                    self.bind(name.text(src), addr, ety, elem);
                    return;
                }
                // Resolve the declared slot type up front so a target-typed enum
                // initializer (`Option<int32> a = .Some(40);`) can pick the right
                // monomorph — `.Some` alone is ambiguous across `Option`'s monos.
                // FV-T3: a `function R(P)` *local* is a closure-carrying position,
                // so its slot is the `$Func` value-struct (via `lower_value_ty`).
                // The lambda/method-ref initializer's value (`Func$` or bare
                // `Ptr`) is coerced into it below (`coerce` auto-wraps a `Ptr`).
                let declared = ty
                    .as_ref()
                    .map(|t| lower_value_ty(t, src, self.structs, self.env));
                // MS-T4: remember whether this local is initialized directly from a
                // `scope T()` so we can tag the just-pushed scope-alloc entry with
                // this local's storage slot — letting `lower_delete` de-register an
                // explicit `delete x` of a `scope`-bound local (no double-free).
                let init_is_scope = matches!(
                    init,
                    Some(Expr::Prefix {
                        kw: PrefixKw::Scope,
                        ..
                    })
                );
                // The number of scope-alloc entries on the top frame BEFORE the
                // initializer runs — so we can spot the entry the `scope` push adds.
                let scope_top_len_before = self.scope_allocs.last().map_or(0, |(_, f)| f.len());
                let (init_val, init_ty) = match init {
                    Some(e) => {
                        let hint = ty.as_ref().and_then(|t| self.enum_name_of_ty(t, src));
                        let arr_el = match ty {
                            Some(t @ AstType::Array { .. }) => pointer_elem_env(t, src, self.structs, self.env),
                            _ => None,
                        };
                        let saved_arr = std::mem::replace(&mut self.arr_target, arr_el);
                        let (v, t) = declared
                            .and_then(|target| self.lower_arg_targeted(target, e, src))
                            .unwrap_or_else(|| self.expr_enum_hinted(e, hint.as_deref(), src));
                        self.arr_target = saved_arr;
                        (Some(v), Some(t))
                    }
                    None => (None, None),
                };
                let slot_ty = declared.unwrap_or_else(|| init_ty.unwrap_or(IrType::I64));
                let slot = self.fb.alloca(slot_ty);
                // Coerce the initializer to the slot's type before storing —
                // otherwise e.g. `int32 x = 0` stores an i64 literal into a
                // 4-byte slot, overrunning the stack (a store's width follows
                // the value type under opaque pointers).
                // N10: `T x = ?;` asks for an uninitialized slot: store nothing
                // (storing `undef` would be an undef that reaches a value).
                let explicit_uninit =
                    matches!(init, Some(Expr::Ident(q)) if q.text(src) == "?");
                if let (Some(v), Some(t)) = (init_val, init_ty)
                    && !explicit_uninit
                {
                    let v = self.coerce(v, t, slot_ty);
                    self.fb.store(slot.clone(), v);
                }
                // Record the element type for a typed-pointer local (`T* p`),
                // resolving `T` through the monomorph env.
                let elem = ty
                    .as_ref()
                    .and_then(|t| pointer_elem_env(t, src, self.structs, self.env))
                    .or_else(|| match init {
                        Some(Expr::Unary { op: UnOp::AddrOf, .. }) if ty.as_ref().is_none_or(|t| matches!(t, AstType::Var(_))) => {
                            self.last_addr_elem.take()
                        }
                        // N12: `var p = scope S();` for a value struct is an `S*`.
                        Some(Expr::Prefix { kw: PrefixKw::New | PrefixKw::Scope, .. }) if slot_ty == IrType::Ptr => {
                            self.last_addr_elem.take()
                        }
                        _ => None,
                    });
                self.bind(name.text(src), slot.clone(), slot_ty, elem);
                // MS-T4: if this local was initialized from a `scope T()` and the
                // scope lowering pushed a new tracking entry onto the top frame,
                // tag that entry with this local's storage slot so an explicit
                // `delete x` later can de-register it (preventing a double-free
                // between the manual delete and the frame's scope cleanup).
                if init_is_scope
                    && let Some((_, frame)) = self.scope_allocs.last_mut()
                    && frame.len() > scope_top_len_before
                    && let Some(last) = frame.last_mut()
                {
                    match last {
                        ScopeAlloc::Direct { bind_slot, .. }
                        | ScopeAlloc::Slot { bind_slot, .. }
                        | ScopeAlloc::RawSlot { bind_slot, .. } => *bind_slot = Some(slot.clone()),
                        // A `foreach` Dispose hook is never produced by a `scope
                        // T()` initializer, so this arm is unreachable on this
                        // path; leave it untouched (no bind_slot to tag).
                        ScopeAlloc::DisposeHook { .. } | ScopeAlloc::StructDtor { .. } => {}
                    }
                }
                // N5: a value-struct local with a destructor (or fields that need
                // one) is destroyed at the end of its block, on every exit edge.
                if init.is_some()
                    && let IrType::Struct(sid) = slot_ty
                    && self.value_struct_needs_dtor(sid)
                    && let Some((_, frame)) = self.scope_allocs.last_mut()
                {
                    frame.push(ScopeAlloc::StructDtor { addr: slot.clone(), id: sid });
                }
                // N14: `var x = <enum-typed expr>;` keeps the enum, so a bare
                // `.Case` compared with `x` resolves.
                if matches!(ty, None | Some(AstType::Var(_)))
                    && let Some(e) = init
                    && let Some(en) = self.enum_of_expr(e, src)
                {
                    self.enum_locals.insert(name.text(src).to_string(), en);
                }
                if let Some(t) = ty {
                    self.note_enum_local(name.text(src), t, src);
                } else if let Some(e) = init {
                    // N9: `var r = Get();` keeps `Get`'s generic-arg enums.
                    let args = self.arg_enums_of_expr(e, src);
                    if args.is_empty() {
                        self.enum_arg_locals.remove(name.text(src));
                    } else {
                        self.enum_arg_locals.insert(name.text(src).to_string(), args);
                    }
                }
                // A heap-array local (`T[] a`): remember it's an array so `a.Count`
                // reads the length header and `delete a` frees the real block base.
                if matches!(ty, Some(AstType::Array { .. })) {
                    self.array_locals.insert(name.text(src).to_string());
                }
                // A `function R(P)` local holds a `$Func` value (slot type set
                // above via `lower_value_ty`); record its signature so a later
                // `name(args)` lowers to the uniform indirect call (load
                // `code`/`target`, §5.3). A `delegate`-typed local stays bare
                // `Ptr` and is not callable through this path (gated).
                if let Some(AstType::Function {
                    return_ty,
                    params,
                    is_delegate: _,
                    ..
                }) = ty
                {
                    let ret = lower_value_ty(return_ty, src, self.structs, self.env);
                    let ptys: Vec<IrType> = params
                        .iter()
                        .map(|p| fn_param_ty(p, src, self.structs, self.env))
                        .collect();
                    self.fn_sigs.insert(name.text(src).to_string(), (ret, ptys));
                    // N13: a lambda behind it binds its `ref` params by address.
                    if params.iter().any(|p| is_ref_fn_param(p, src))
                        && let Some(Expr::Lambda { span, .. }) = init.as_ref().map(lambda_core)
                        && let Some(sym) = self.structs.lambda_names.get(span)
                    {
                        let elems: Vec<Option<IrType>> = params
                            .iter()
                            .map(|p| is_ref_fn_param(p, src).then(|| lower_value_ty(p, src, self.structs, self.env)))
                            .collect();
                        self.structs.lambda_ref_params.borrow_mut().insert(sym.clone(), elems);
                    }
                } else if let Some(sig) = ty.as_ref().and_then(|t| delegate_sig_of(t, src, self.structs, self.env)) {
                    // N4/DE-T1: a named-delegate local is callable like `function`.
                    self.fn_sigs.insert(name.text(src).to_string(), sig);
                } else if ty.is_none()
                    && let Some(Expr::Call { callee, .. }) = init.as_ref()
                    && let Expr::Ident(cs) = &**callee
                    && let Some(sig) = self.local_fn_ret_sigs.get(cs.text(src)).cloned()
                {
                    // N13: `var act = Outer();` where the local function
                    // `Outer` returns a delegate or `function`: `act()` calls it.
                    self.fn_sigs.insert(name.text(src).to_string(), sig);
                }
                // N13: a lambda behind `scope`/`new` (`delegate int(int a) d =
                // scope [&] (a) => …;`) takes its param types from the local.
                if let Some(e) = init.as_ref()
                    && !matches!(e, Expr::Lambda { .. })
                    && let Some(sig) = self.fn_sigs.get(name.text(src)).cloned()
                {
                    self.record_inline_lambda_sigs(&[Some(sig)], std::slice::from_ref(e));
                }
            }
            Stmt::Return { value, .. } => {
                // Coerce the returned value to the function's return type so
                // the IR's `ret` always matches the signature (a void function
                // discards any value).
                let v = if self.ret_ty == IrType::Void {
                    None
                } else {
                    value.as_ref().map(|e| {
                        // FV-T7: a lambda written directly in a `return` position
                        // (`return x => x + n;`) is collected as an INLINE lambda
                        // (T6a) but has no call-arg target to type its params from.
                        // Seed its `(ret, ptys)` from the method's declared return
                        // function signature (`ret_fn_sig`) so the emit pass binds
                        // the lambda body's params at the right IR types — the
                        // return-position analogue of T6b's call-arg target-typing.
                        self.record_return_lambda_sig(e);
                        // Target-type a `.Some(x)` / `.(args)` / `(a,b)` / `.{ }`
                        // return against the function's return type before falling
                        // back to a plain eval — via the one canonical try-order.
                        let ret_ty = self.ret_ty;
                        let hint = self.ret_enum.clone();
                        self.payload_hint_cands = self.ret_arg_enums.clone();
                        let r = self.lower_arg_targeted(ret_ty, e, src);
                        self.payload_hint_cands.clear();
                        let (v, t) = r.unwrap_or_else(|| self.expr_enum_hinted(e, hint.as_deref(), src));
                        self.coerce(v, t, ret_ty)
                    })
                };
                // The return value is captured (above) *before* `defer`s run, so a
                // deferred mutation can't change it — then unwind every pending
                // defer (LIFO) and free every open scope allocation before `ret`.
                self.emit_dtor_exit();
                let defs: Vec<_> = self.defers.iter().flatten().cloned().collect();
                self.run_cleanups(defs, 0, src);
                self.ret(v);
            }
            Stmt::If {
                cond, then, els, ..
            } => {
                let (cv, ct) = self.expr(cond, src);
                let cond_v = self.coerce_bool(cv, ct);
                let then_b = self.fb.create_block("if.then");
                let join_b = self.fb.create_block("if.join");
                let else_b = if els.is_some() {
                    self.fb.create_block("if.else")
                } else {
                    join_b
                };
                self.fb.cond_br(cond_v, then_b, else_b);
                self.terminated = true;

                self.switch(then_b);
                self.stmt(then, src);
                if !self.terminated {
                    self.fb.br(join_b);
                }
                if let Some(e) = els {
                    self.switch(else_b);
                    self.stmt(e, src);
                    if !self.terminated {
                        self.fb.br(join_b);
                    }
                }
                self.switch(join_b);
            }
            Stmt::While { cond, body, .. } => {
                let head = self.fb.create_block("while.head");
                let body_b = self.fb.create_block("while.body");
                let exit = self.fb.create_block("while.exit");
                self.fb.br(head);
                self.switch(head);
                let (cv, ct) = self.expr(cond, src);
                let cond_v = self.coerce_bool(cv, ct);
                self.fb.cond_br(cond_v, body_b, exit);
                self.terminated = true;
                self.switch(body_b);
                self.loops.push((head, exit, self.scope_allocs.len())); // continue → re-test the head
                self.stmt(body, src);
                self.loops.pop();
                if !self.terminated {
                    self.fb.br(head);
                }
                self.switch(exit);
            }
            Stmt::DoWhile { body, cond, .. } => {
                // Body runs once before the test. `continue` re-tests the cond.
                let body_b = self.fb.create_block("do.body");
                let cond_b = self.fb.create_block("do.cond");
                let exit = self.fb.create_block("do.exit");
                self.fb.br(body_b);
                self.switch(body_b);
                self.loops.push((cond_b, exit, self.scope_allocs.len()));
                self.stmt(body, src);
                self.loops.pop();
                if !self.terminated {
                    self.fb.br(cond_b);
                }
                self.switch(cond_b);
                let (cv, ct) = self.expr(cond, src);
                let cond_v = self.coerce_bool(cv, ct);
                self.fb.cond_br(cond_v, body_b, exit);
                self.terminated = true;
                self.switch(exit);
            }
            Stmt::For {
                init,
                init_extra,
                cond,
                update,
                update_extra,
                body,
                ..
            } => {
                // C-style `for (init; cond; update) body`. The loop variable
                // lives in its own scope; `continue` runs `update` then re-tests.
                self.scopes.push(HashMap::new());
                if let Some(init) = init {
                    self.stmt(init, src);
                }
                for s in init_extra {
                    self.stmt(s, src);
                }
                let head = self.fb.create_block("for.head");
                let body_b = self.fb.create_block("for.body");
                let cont = self.fb.create_block("for.cont");
                let exit = self.fb.create_block("for.exit");
                self.fb.br(head);
                // head: test the cond (an absent cond loops unconditionally).
                self.switch(head);
                let cond_v = match cond {
                    Some(c) => {
                        let (cv, ct) = self.expr(c, src);
                        self.coerce_bool(cv, ct)
                    }
                    None => Value::bool(true),
                };
                self.fb.cond_br(cond_v, body_b, exit);
                self.terminated = true;
                // body → cont
                self.switch(body_b);
                self.loops.push((cont, exit, self.scope_allocs.len()));
                self.stmt(body, src);
                self.loops.pop();
                if !self.terminated {
                    self.fb.br(cont);
                }
                // cont: run the update(s), then back to the head.
                self.switch(cont);
                if let Some(u) = update {
                    self.expr(u, src);
                }
                for u in update_extra {
                    self.expr(u, src);
                }
                self.fb.br(head);
                self.switch(exit);
                self.scopes.pop();
            }
            Stmt::ForEach {
                name, iter, body, ..
            } => {
                // Two iterable shapes lower to counting loops (both with
                // `break`/`continue` wired to the loop stack): a numeric range
                // `lo..<hi` / `lo...hi`, or a List-like receiver with
                // `Count() -> int` + `Get(int) -> T`. Anything else degrades to a
                // skipped body.
                // N11: the count loop `for (int i < n)` (the parser keeps `n`
                // as the iterable; the `<` follows the name) is `0..<n`. It
                // used to fall to the skipped-body case below.
                let count_loop = src
                    .get(name.hi as usize..)
                    .is_some_and(|t| t.trim_start().starts_with('<'));
                // N14: `(lo..<hi).Reversed` / `(lo...hi).Reversed` counts down.
                let (iter, rev) = match iter {
                    Expr::Member { base, name: m, .. } if m.text(src) == "Reversed"
                        && matches!(strip_parens(base), Expr::Binary { op: AstBin::Range | AstBin::ClosedRange, .. }) =>
                    {
                        (strip_parens(base), true)
                    }
                    other => (other, false),
                };
                let range = match iter {
                    Expr::Binary {
                        op: rop @ (AstBin::Range | AstBin::ClosedRange),
                        lhs,
                        rhs,
                        ..
                    } if !count_loop => Some((*rop, Some(&**lhs), &**rhs)),
                    _ if count_loop => Some((AstBin::Range, None, iter)),
                    _ => None,
                };
                if let Some((rop, lhs, rhs)) = range {
                    // `for (var i in lo..<hi)` → `for (i = lo; i </<= hi; i += 1)`.
                    let ((lo, lot), (hi, hit)) = match lhs {
                        Some(l) => {
                            let lo = self.expr(l, src);
                            (lo, self.expr(rhs, src))
                        }
                        None => {
                            let (hi, hit) = self.expr(rhs, src);
                            ((Value::int(0, hit), hit), (hi, hit))
                        }
                    };
                    let ity = common_type(lot, hit);
                    let lo = self.coerce(lo, lot, ity);
                    let hi = self.coerce(hi, hit, ity);
                    // Reversed: start at the last value, stop below `lo`.
                    let (lo, hi) = if rev {
                        let last = if matches!(rop, AstBin::ClosedRange) {
                            hi
                        } else {
                            self.fb.bin(IrBin::Sub, hi, Value::int(1, ity), ity)
                        };
                        (last, lo)
                    } else {
                        (lo, hi)
                    };
                    self.scopes.push(HashMap::new());
                    let hi_slot = self.fb.alloca(ity);
                    self.fb.store(hi_slot.clone(), hi);
                    let var_slot = self.fb.alloca(ity);
                    self.fb.store(var_slot.clone(), lo);
                    self.bind_foreach(*name, var_slot.clone(), ity, src);
                    let head = self.fb.create_block("foreach.head");
                    let body_b = self.fb.create_block("foreach.body");
                    let cont = self.fb.create_block("foreach.cont");
                    let exit = self.fb.create_block("foreach.exit");
                    self.fb.br(head);
                    self.switch(head);
                    let iv = self.fb.load(var_slot.clone(), ity);
                    let hv = self.fb.load(hi_slot.clone(), ity);
                    let pred = if rev {
                        CmpPred::Sge
                    } else if matches!(rop, AstBin::ClosedRange) {
                        CmpPred::Sle
                    } else {
                        CmpPred::Slt
                    };
                    let test = self.fb.cmp(pred, iv, hv);
                    self.fb.cond_br(test, body_b, exit);
                    self.terminated = true;
                    self.switch(body_b);
                    self.loops.push((cont, exit, self.scope_allocs.len()));
                    self.stmt(body, src);
                    self.loops.pop();
                    if !self.terminated {
                        self.fb.br(cont);
                    }
                    self.switch(cont);
                    let iv = self.fb.load(var_slot.clone(), ity);
                    let step = if rev { IrBin::Sub } else { IrBin::Add };
                    let inc = self.fb.bin(step, iv, Value::int(1, ity), ity);
                    self.fb.store(var_slot, inc);
                    self.fb.br(head);
                    self.switch(exit);
                    self.scopes.pop();
                    return;
                }
                // `for (x in arr)` over a heap-array local → an indexed loop
                // `for (i = 0; i < arr.Count; i += 1) { x = arr[i]; body }`. The
                // element address is the same typed-pointer index `a[i]` uses.
                if let Expr::Ident(s) = iter
                    && self.array_locals.contains(s.text(src))
                    && let Some(elem_ty) = self.lookup_elem(s.text(src))
                {
                    let (arr, _) = self.expr(iter, src);
                    self.scopes.push(HashMap::new());
                    let hdr =
                        self.fb
                            .elem_addr(arr.clone(), IrType::U8, Value::int(-8, IrType::I64));
                    let count = self.fb.load(hdr, IrType::I64);
                    let arr_slot = self.fb.alloca(IrType::Ptr);
                    self.fb.store(arr_slot.clone(), arr);
                    let cnt_slot = self.fb.alloca(IrType::I64);
                    self.fb.store(cnt_slot.clone(), count);
                    let idx_slot = self.fb.alloca(IrType::I64);
                    self.fb.store(idx_slot.clone(), Value::int(0, IrType::I64));
                    let var_slot = self.fb.alloca(elem_ty);
                    self.bind_foreach(*name, var_slot.clone(), elem_ty, src);
                    let head = self.fb.create_block("foreach.head");
                    let body_b = self.fb.create_block("foreach.body");
                    let cont = self.fb.create_block("foreach.cont");
                    let exit = self.fb.create_block("foreach.exit");
                    self.fb.br(head);
                    self.switch(head);
                    let iv = self.fb.load(idx_slot.clone(), IrType::I64);
                    let cv = self.fb.load(cnt_slot.clone(), IrType::I64);
                    let test = self.fb.cmp(CmpPred::Slt, iv, cv);
                    self.fb.cond_br(test, body_b, exit);
                    self.terminated = true;
                    self.switch(body_b);
                    let base = self.fb.load(arr_slot.clone(), IrType::Ptr);
                    let iv = self.fb.load(idx_slot.clone(), IrType::I64);
                    let ep = self.fb.elem_addr(base, elem_ty, iv);
                    let ev = self.fb.load(ep, elem_ty);
                    self.fb.store(var_slot.clone(), ev);
                    self.loops.push((cont, exit, self.scope_allocs.len()));
                    self.stmt(body, src);
                    self.loops.pop();
                    if !self.terminated {
                        self.fb.br(cont);
                    }
                    self.switch(cont);
                    let iv = self.fb.load(idx_slot.clone(), IrType::I64);
                    let inc = self.fb.bin(IrBin::Add, iv, Value::int(1, IrType::I64), IrType::I64);
                    self.fb.store(idx_slot, inc);
                    self.fb.br(head);
                    self.switch(exit);
                    self.scopes.pop();
                    return;
                }
                // `for (name in coll)` over a List-like receiver — one with
                // `Count() -> int` and `Get(int) -> T` (e.g. corlib `List<T>`).
                // Lowered as an indexed loop: `for (i = 0; i < coll.Count();
                // i += 1) { name = coll.Get(i); body }`. A non-iterable
                // collection (no Count/Get) degrades to a skipped body.
                let (coll, coll_ty) = self.expr(iter, src);
                let sigs = if let IrType::Ref(id) = coll_ty {
                    let count = self.structs.methods[id.0 as usize]
                        .get("Count")
                        .and_then(|c| pick_overload(c, &[], true))
                        .cloned();
                    let get = self.structs.methods[id.0 as usize]
                        .get("Get")
                        .and_then(|c| pick_overload(c, &[IrType::I64], true))
                        .cloned();
                    count.zip(get)
                } else {
                    None
                };
                if let Some((count_sig, get_sig)) = sigs {
                    let idx_ty = get_sig.params[1];
                    let elem_ty = get_sig.ret;
                    self.scopes.push(HashMap::new());
                    // Evaluate the collection once; index + loop-var slots.
                    let coll_slot = self.fb.alloca(coll_ty);
                    self.fb.store(coll_slot.clone(), coll);
                    let idx_slot = self.fb.alloca(idx_ty);
                    self.fb.store(idx_slot.clone(), Value::int(0, idx_ty));
                    let var_slot = self.fb.alloca(elem_ty);
                    self.bind_foreach(*name, var_slot.clone(), elem_ty, src);
                    let head = self.fb.create_block("foreach.head");
                    let body_b = self.fb.create_block("foreach.body");
                    let cont = self.fb.create_block("foreach.cont");
                    let exit = self.fb.create_block("foreach.exit");
                    self.fb.br(head);
                    // head: i < coll.Count()
                    self.switch(head);
                    let cv = self.fb.load(coll_slot.clone(), coll_ty);
                    let cnt = self
                        .fb
                        .call(count_sig.full_name.clone(), vec![cv], count_sig.ret);
                    let cnt = self.coerce(cnt, count_sig.ret, idx_ty);
                    let iv = self.fb.load(idx_slot.clone(), idx_ty);
                    let test = self.fb.cmp(CmpPred::Slt, iv, cnt);
                    self.fb.cond_br(test, body_b, exit);
                    self.terminated = true;
                    // body: name = coll.Get(i); <body>
                    self.switch(body_b);
                    let cv = self.fb.load(coll_slot.clone(), coll_ty);
                    let iv = self.fb.load(idx_slot.clone(), idx_ty);
                    let elem = self
                        .fb
                        .call(get_sig.full_name.clone(), vec![cv, iv], elem_ty);
                    self.fb.store(var_slot.clone(), elem);
                    self.loops.push((cont, exit, self.scope_allocs.len()));
                    self.stmt(body, src);
                    self.loops.pop();
                    if !self.terminated {
                        self.fb.br(cont);
                    }
                    // cont: i += 1; back to head
                    self.switch(cont);
                    let iv = self.fb.load(idx_slot.clone(), idx_ty);
                    let inc = self.fb.bin(IrBin::Add, iv, Value::int(1, idx_ty), idx_ty);
                    self.fb.store(idx_slot, inc);
                    self.fb.br(head);
                    self.switch(exit);
                    self.scopes.pop();
                    return;
                }
                // IT-T1: the FIFTH `foreach` branch — the enumerator protocol over
                // a USER type exposing `GetEnumerator()`. Reached only when the
                // Count/Get probe above yields `None` (`coll`/`coll_ty` stay in
                // scope), so the five pinned Count/Get foreach programs are
                // byte-identical. Resolve `recv.GetEnumerator()` → an enumerator
                // `e : Struct(eid)` (value) or `Ref(eid)` (heap); head on
                // `e.MoveNext() -> bool`, bind the loop var from `e.Current`
                // (`get_Current`), and `e.Dispose()` on every exit edge via a
                // scope-cleanup hook (R6). All members resolve by name through the
                // same `pick_overload` probe; `.cloned()` is mandatory to end the
                // `self.structs.methods` borrow before emitting (else `&mut self`
                // calls can't run — exactly as the Count/Get path does).
                if let IrType::Ref(cid) | IrType::Struct(cid) = coll_ty {
                    let ge = self.structs.methods[cid.0 as usize]
                        .get("GetEnumerator")
                        .and_then(|c| pick_overload(c, &[], true))
                        .cloned();
                    if let Some(ge) = ge
                        && let IrType::Struct(eid) | IrType::Ref(eid) = ge.ret
                    {
                        let mn = self.structs.methods[eid.0 as usize]
                            .get("MoveNext")
                            .and_then(|c| pick_overload(c, &[], true))
                            .cloned();
                        let cur = self.structs.methods[eid.0 as usize]
                            .get("get_Current")
                            .and_then(|c| pick_overload(c, &[], true))
                            .cloned();
                        // `Dispose` is OPTIONAL — `None` ⇒ no hook, no call emitted.
                        let disp = self.structs.methods[eid.0 as usize]
                            .get("Dispose")
                            .and_then(|c| pick_overload(c, &[], true))
                            .cloned();
                        if let (Some(mn), Some(cur)) = (mn, cur) {
                            let enum_ty = ge.ret;
                            // `via_load`: a `Ref` enumerator stores a pointer in
                            // `e_slot`, loaded per use; a value-struct enumerator's
                            // body IS the `e_slot` alloca address (R6 — the same
                            // address across MoveNext/Current/Dispose so state
                            // persists; a reloaded copy would loop forever).
                            let enum_is_ref = matches!(enum_ty, IrType::Ref(_));
                            let elem_ty = cur.ret;

                            self.scopes.push(HashMap::new());

                            // (a) Form `GetEnumerator`'s receiver `this`:
                            //   - `Ref(id)` collection → `coll` IS the heap body.
                            //   - `Struct(id)` collection (incl. an rvalue value
                            //     struct) → materialize into an alloca; pass its
                            //     address (instance methods always want a pointer
                            //     `this`).
                            let recv_this = if let IrType::Ref(_) = coll_ty {
                                coll
                            } else {
                                let c_slot = self.fb.alloca(coll_ty);
                                self.fb.store(c_slot.clone(), coll);
                                c_slot
                            };
                            // (b) Evaluate the enumerator ONCE into its own slot.
                            let e_slot = self.fb.alloca(enum_ty);
                            let (e_val, _) =
                                self.call_instance_on_ptr(&ge, recv_this, Vec::new());
                            self.fb.store(e_slot.clone(), e_val);

                            // (c) The enumerator `this` for all three calls: the
                            // SAME pointer every iteration (R6). For a value struct
                            // it is the `e_slot` address; for a `Ref` it is loaded
                            // from `e_slot` at each use.
                            let var_slot = self.fb.alloca(elem_ty);
                            self.bind_foreach(*name, var_slot.clone(), elem_ty, src);

                            // (d) Register `Dispose` as a scope-cleanup hook in a
                            // dedicated frame BELOW the loop's captured depth (R6).
                            // `loops.push` captures depth AFTER this frame is pushed
                            // so `break`/`continue`'s `free_scopes_down_to(depth)`
                            // frees only the body's inner frames — NOT this one — so
                            // they never double-Dispose. The hook fires once on:
                            //   - normal fall-off / `break`: via `free_scope_top` at
                            //     `exit` (both branch to `exit`),
                            //   - `return`: via `free_all_scopes` (`lower.rs` return
                            //     arm) — disposes then `ret`, never reaching `exit`.
                            self.scope_allocs
                                .push((self.fb.current_block(), Vec::new()));
                            if let Some(disp) = &disp {
                                let frame = &mut self.scope_allocs.last_mut().unwrap().1;
                                frame.push(ScopeAlloc::DisposeHook {
                                    this_ptr: e_slot.clone(),
                                    full_name: disp.full_name.clone(),
                                    via_load: enum_is_ref,
                                });
                            }

                            let head = self.fb.create_block("foreach.head");
                            let body_b = self.fb.create_block("foreach.body");
                            let cont = self.fb.create_block("foreach.cont");
                            let exit = self.fb.create_block("foreach.exit");
                            self.fb.br(head);
                            // head: e.MoveNext() ? body : exit
                            self.switch(head);
                            let this_mn = if enum_is_ref {
                                self.fb.load(e_slot.clone(), IrType::Ptr)
                            } else {
                                e_slot.clone()
                            };
                            let (cond, _) =
                                self.call_instance_on_ptr(&mn, this_mn, Vec::new());
                            self.fb.cond_br(cond, body_b, exit);
                            self.terminated = true;
                            // body: name = e.Current; <body>
                            self.switch(body_b);
                            let this_cur = if enum_is_ref {
                                self.fb.load(e_slot.clone(), IrType::Ptr)
                            } else {
                                e_slot.clone()
                            };
                            let (elem, _) =
                                self.call_instance_on_ptr(&cur, this_cur, Vec::new());
                            self.fb.store(var_slot.clone(), elem);
                            // `break`/`continue` target (cont, exit, depth). `depth`
                            // is the post-enumerator-frame length, so the hook frame
                            // sits below it (see (d)).
                            self.loops
                                .push((cont, exit, self.scope_allocs.len()));
                            self.stmt(body, src);
                            self.loops.pop();
                            if !self.terminated {
                                self.fb.br(cont);
                            }
                            // cont → head (MoveNext advances; no index increment).
                            self.switch(cont);
                            self.fb.br(head);
                            // exit: run the Dispose hook ONCE (normal/break edge),
                            // then pop the enumerator frame + the loop-var scope.
                            self.switch(exit);
                            self.free_scope_top();
                            self.scope_allocs.pop();
                            self.scopes.pop();
                            return;
                        }
                    }
                }
                // N3: `foreach` over an INTERFACE-typed value — `IEnumerator<T>`
                // (drive it in place, not owned) or `IEnumerable<T>` (dispatch
                // `GetEnumerator()` through its itable; the heap enumerator it
                // returns is OWNED by the loop and freed on every exit edge).
                // Each step dispatches `GetNext() -> Result<T>` through the
                // enumerator's itable: `.Ok(v)` binds `v`, `.Err` exits.
                // A CONCRETE class that implements such an interface (and was not
                // claimed by the Count/Get or by-value GetEnumerator branches
                // above) iterates through its own itable block for that interface
                // — the object pointer IS a valid interface receiver.
                let iface_plan = match coll_ty {
                    IrType::Ref(cid) if is_interface(self.structs, cid) => {
                        self.iface_enum_plan(cid).map(|p| (cid, p))
                    }
                    IrType::Ref(cid) if matches!(self.structs.kinds[cid.0 as usize], StructKind::Ref) => self
                        .structs
                        .iface_bases[cid.0 as usize]
                        .iter()
                        .rev()
                        .find_map(|&i| self.iface_enum_plan(i).map(|p| (i, p))),
                    _ => None,
                };
                if let Some((iid, (owned, eiid, rid, ok_disc, elem_ty))) = iface_plan {
                    self.scopes.push(HashMap::new());
                    // The enumerator pointer lives in a slot (loaded per use).
                    // An owned one is registered as a null-guarded `Slot` cleanup
                    // in its own frame BELOW the loop depth, exactly like the
                    // IT-T1 Dispose hook: freed once at `exit` (fall-off/break) or
                    // by `free_all_scopes` on `return`, never by `continue`.
                    let e_slot = self.fb.alloca(IrType::Ptr);
                    let e_val = if owned {
                        self.emit_iface_dispatch(coll, iid, "GetEnumerator", Vec::new())
                            .map(|(v, _)| v)
                            .unwrap_or(Value::Const(Const::Null))
                    } else {
                        coll
                    };
                    self.fb.store(e_slot.clone(), e_val);
                    let var_slot = self.fb.alloca(elem_ty);
                    self.bind_foreach(*name, var_slot.clone(), elem_ty, src);
                    self.scope_allocs.push((self.fb.current_block(), Vec::new()));
                    if owned {
                        let frame = &mut self.scope_allocs.last_mut().unwrap().1;
                        frame.push(ScopeAlloc::Slot {
                            slot: e_slot.clone(),
                            id: eiid,
                            bind_slot: None,
                        });
                    }
                    let rty = IrType::Struct(rid);
                    let r_slot = self.fb.alloca(rty);
                    let head = self.fb.create_block("foreach.head");
                    let body_b = self.fb.create_block("foreach.body");
                    let cont = self.fb.create_block("foreach.cont");
                    let exit = self.fb.create_block("foreach.exit");
                    self.fb.br(head);
                    // head: r = e.GetNext(); r.$disc == Ok ? body : exit
                    self.switch(head);
                    let e = self.fb.load(e_slot.clone(), IrType::Ptr);
                    let r = self
                        .emit_iface_dispatch(e, eiid, "GetNext", Vec::new())
                        .map(|(v, _)| v)
                        .unwrap_or_else(|| undef(rty));
                    self.fb.store(r_slot.clone(), r);
                    let i32t = IrType::Int {
                        bits: 32,
                        signed: true,
                    };
                    let da = self.fb.field_addr(r_slot.clone(), rid, 0);
                    let disc = self.fb.load(da, i32t);
                    let is_ok = self.fb.cmp(CmpPred::Eq, disc, Value::int(ok_disc as i128, i32t));
                    self.fb.cond_br(is_ok, body_b, exit);
                    self.terminated = true;
                    // body: name = r.$p0; <body>
                    self.switch(body_b);
                    let pa = self.fb.field_addr(r_slot.clone(), rid, 1);
                    let elem = self.fb.load(pa, elem_ty);
                    self.fb.store(var_slot.clone(), elem);
                    self.loops.push((cont, exit, self.scope_allocs.len()));
                    self.stmt(body, src);
                    self.loops.pop();
                    if !self.terminated {
                        self.fb.br(cont);
                    }
                    self.switch(cont);
                    self.fb.br(head);
                    self.switch(exit);
                    self.free_scope_top();
                    self.scope_allocs.pop();
                    self.scopes.pop();
                    return;
                }
                // else: a non-iterable collection (no Count/Get, no
                // GetEnumerator/MoveNext/Current) degrades to a skipped body —
                // unchanged from before IT-T1.
            }
            Stmt::Break { .. } => {
                if let Some(&(_, brk, depth)) = self.loops.last() {
                    // MS-T4: free the `scope` allocations of the frames being
                    // exited (everything pushed since loop entry) before branching
                    // out — exactly once on this exit edge, mirroring how `return`
                    // runs `free_all_scopes`, but bounded to the loop's depth range.
                    self.free_scopes_down_to(depth);
                    self.fb.br(brk);
                    self.terminated = true;
                }
            }
            Stmt::Continue { .. } => {
                if let Some(&(cont, _, depth)) = self.loops.last() {
                    // MS-T4: a `continue` also exits the inner frames (the current
                    // iteration's blocks) before re-testing — free their `scope`
                    // allocs in the same depth-bounded, exactly-once way.
                    self.free_scopes_down_to(depth);
                    self.fb.br(cont);
                    self.terminated = true;
                }
            }
            Stmt::Switch {
                scrutinee, arms, ..
            } => {
                // Value switch: evaluate the scrutinee once, then a chain of
                // `==` tests. Beef arms don't fall through, so each body
                // branches to a single exit. A `break` inside an arm exits the
                // switch; `continue` still targets the enclosing loop.
                let (sv, st) = self.expr(scrutinee, src);
                // Payload-enum `match`: a discriminant test per arm + payload
                // binding, instead of the scalar value-equality chain below. The
                // scrutinee is either the enum value (`Struct(eid)`) or a pointer
                // to it (`Ref(eid)` — `switch (this)` in an enum instance method,
                // the MX-T4.5 shape); both route to the payload match.
                if let IrType::Struct(eid) | IrType::Ref(eid) = st
                    && self.structs.enum_cases.contains_key(&eid)
                {
                    let cands = self.arg_enums_of_expr(scrutinee, src);
                    let saved = std::mem::replace(&mut self.scrut_cands, cands);
                    self.lower_enum_match(sv, st, eid, arms, src);
                    self.scrut_cands = saved;
                    return;
                }
                let exit = self.fb.create_block("switch.exit");
                let body_blocks: Vec<BlockId> = (0..arms.len())
                    .map(|i| self.fb.create_block(format!("switch.case{i}")))
                    .collect();
                // The `default` arm (a patternless arm) is the chain's final
                // else; with no default, a miss falls straight to the exit.
                let default_target = arms
                    .iter()
                    .position(|a| a.pattern.is_none())
                    .map(|i| body_blocks[i])
                    .unwrap_or(exit);
                let cont = self.loops.last().map(|&(c, _, _)| c).unwrap_or(exit);

                // An int-backed enum scrutinee (e.g. a `Color` local) lowers to
                // `int32`, so a bare `.Case` pattern needs the enum name to
                // resolve. Recover it from the scrutinee when it's a tracked
                // local/param; the scrutinee determines the enum, per Beef.
                let scrut_enum: Option<String> = match scrutinee {
                    Expr::Ident(s) => self.enum_locals.get(s.text(src)).cloned(),
                    _ => None,
                };
                let case_idxs: Vec<usize> = (0..arms.len())
                    .filter(|&i| arms[i].pattern.is_some())
                    .collect();
                if case_idxs.is_empty() {
                    self.fb.br(default_target);
                    self.terminated = true;
                }
                for (chain_i, &arm_i) in case_idxs.iter().enumerate() {
                    // A multi-value case `case a, b, c:` matches if the scrutinee
                    // equals any listed value — fold the per-value `==` with `or`.
                    // Label expressions are constants/side-effect-free, so testing
                    // them all unconditionally is fine.
                    let pat = arms[arm_i].pattern.as_ref().unwrap();
                    let mut eq: Option<Value> = None;
                    for p in std::iter::once(pat).chain(arms[arm_i].extra.iter()) {
                        let (pv, pt) = self.lower_case_value(p, scrut_enum.as_deref(), src);
                        let ct = common_type(st, pt);
                        let l = self.coerce(sv.clone(), st, ct);
                        let r = self.coerce(pv, pt, ct);
                        let cmp = self.fb.cmp(CmpPred::Eq, l, r);
                        eq = Some(match eq {
                            None => cmp,
                            Some(prev) => self.fb.bin(IrBin::Or, prev, cmp, IrType::Bool),
                        });
                    }
                    let eq = eq.unwrap();
                    let last = chain_i + 1 == case_idxs.len();
                    let next = if last {
                        default_target
                    } else {
                        self.fb.create_block("switch.test")
                    };
                    if let Some(g) = arms[arm_i].guard.as_ref() {
                        // `case v when guard:` — the value must match *and* the
                        // guard hold. Evaluate the guard only on a value match.
                        let guard_b = self.fb.create_block("switch.guard");
                        self.fb.cond_br(eq, guard_b, next);
                        self.switch(guard_b);
                        let (gv, gt) = self.expr(g, src);
                        let gb = self.coerce_bool(gv, gt);
                        self.fb.cond_br(gb, body_blocks[arm_i], next);
                    } else {
                        self.fb.cond_br(eq, body_blocks[arm_i], next);
                    }
                    self.terminated = true;
                    if !last {
                        self.switch(next);
                    }
                }
                self.loops.push((cont, exit, self.scope_allocs.len()));
                for i in 0..arms.len() {
                    self.switch(body_blocks[i]);
                    for s in &arms[i].body {
                        self.stmt(s, src);
                        if self.terminated {
                            break;
                        }
                    }
                    if !self.terminated {
                        self.fb.br(exit);
                    }
                }
                self.loops.pop();
                self.switch(exit);
            }
            // `defer stmt;` — queue the statement to run at the enclosing block's
            // exit (in reverse declaration order). The body is cloned so it can be
            // lowered later when the scope closes (or a `return` unwinds it).
            Stmt::Defer { body, .. } => {
                let mark = (
                    self.scope_allocs.len().saturating_sub(1),
                    self.scope_allocs.last().map_or(0, |f| f.1.len()),
                );
                if let Some(scope) = self.defers.last_mut() {
                    scope.push(((**body).clone(), mark));
                }
            }
            // A local (nested) function: its body is emitted separately (the
            // `$localfn{N}` symbol assigned in the pre-pass); here we just bring
            // the name into scope so a bare call resolves to a direct call.
            Stmt::LocalFunction {
                return_ty,
                name,
                params,
                generic_params,
                body,
                ..
            } if generic_params.is_empty() => {
                if let Some(sym) = self.structs.local_fn_syms.get(name).cloned() {
                    let ret = lower_value_ty(return_ty, src, self.structs, self.env);
                    let ptys: Vec<IrType> = params
                        .iter()
                        .map(|p| param_ir_ty(p, src, self.structs, self.env))
                        .collect();
                    if let Some(sig) = ret_fn_sig_of_ty(return_ty, src, self.structs, self.env) {
                        self.local_fn_ret_sigs.insert(name.text(src).to_string(), sig);
                    }
                    // N14: the enclosing locals the body names are captured by
                    // reference: an env array holds each one's address, freed
                    // at the end of the declaring block.
                    let pnames: Vec<Span> = params.iter().filter_map(|p| p.name).collect();
                    let caps = self.detect_captures(body, &pnames, src);
                    self.structs.local_fn_caps.borrow_mut().insert(
                        sym.clone(),
                        caps.iter().map(|(n, _, t)| (n.clone(), *t)).collect(),
                    );
                    let envv = if caps.is_empty() {
                        Value::Const(Const::Null)
                    } else {
                        let env = self.heap_alloc(
                            Value::int(caps.len() as i128 * 8, IrType::I64),
                            AllocKind::Raw,
                            IrType::Ptr,
                            Some((*name, src)),
                        );
                        for (i, (_n, slot, _t)) in caps.iter().enumerate() {
                            let dst = self.fb.elem_addr(env.clone(), IrType::Ptr, Value::int(i as i128, IrType::I64));
                            self.fb.store(dst, slot.clone());
                        }
                        let es = self.fb.entry_null_slot();
                        self.fb.store(es.clone(), env.clone());
                        if let Some((_, frame)) = self.scope_allocs.last_mut() {
                            frame.push(ScopeAlloc::RawSlot { slot: es, bind_slot: None });
                        }
                        env
                    };
                    self.local_fns
                        .insert(name.text(src).to_string(), (sym, ret, ptys, envv));
                }
            }
            // A statement-scope mixin declaration (MX-T1). It emits NO IR — a
            // mixin is spliced at its call sites, not lowered as a function.
            // Mixin EXPANSION (splicing) is MX-T3; until then `Stmt::MixinDecl`
            // is an intentional no-op. This matches the pre-MX-T1 verifiable
            // behavior closely enough that `Mixins.bf` stays verify-clean: the
            // declaration produces nothing, and each `Name!(args)` call site
            // lowers via the `Expr::MixinCall` arm to the old verifiable path.
            Stmt::MixinDecl { .. } => {}
            // IT-T2 (R8): a raw `yield` reaching lowering means the eager
            // generator rewrite (`rewrite_generators`) did NOT consume it — i.e.
            // a `yield` in a method whose return type is not `List<E>` (the v1
            // generator precondition). That is a USER error, not an internal
            // invariant, so this arm is a DIAGNOSTIC (a stderr note), never
            // `unreachable!`/`panic!` (which would turn user input into a compiler
            // crash and fail the "no panics" verify gate). No IR is emitted — the
            // statement is skipped, control falls through cleanly.
            Stmt::YieldReturn { .. } | Stmt::YieldBreak { .. } => {
                eprintln!(
                    "newbf: `yield` outside a `List<E>`-returning generator — a generator \
                     must declare a `List<E>` return type for v1 eager materialization; \
                     this `yield` is ignored"
                );
            }
            // local-function — not in the kernel yet. Skipped (no IR
            // emitted), never panicking.
            _ => {}
        }
    }

    /// Run the current block's `defer`s in reverse declaration order (LIFO). The
    /// block's variable scope is still live, so the deferred code can still see
    /// its locals.
    /// Run queued `defer`s and free the `scope` allocations of frames
    /// `from..` in reverse order of registration (upstream's order: in
    /// `defer:: A(); scope:: B();` the `B` object goes first). `defs` are in
    /// registration order. Stops when a deferred statement terminates.
    fn run_cleanups(&mut self, defs: Vec<(Stmt, (usize, usize))>, from: usize, src: &str) {
        enum Ev {
            Defer(Stmt),
            Alloc(ScopeAlloc),
        }
        let mut evs: Vec<((usize, usize, usize), Ev)> = Vec::new();
        for (k, (st, (fi, c))) in defs.into_iter().enumerate() {
            evs.push(((fi, 2 * c, k), Ev::Defer(st)));
        }
        for fi in from..self.scope_allocs.len() {
            for (i, a) in self.scope_allocs[fi].1.iter().enumerate() {
                evs.push(((fi, 2 * i + 1, 0), Ev::Alloc(a.clone())));
            }
        }
        evs.sort_by(|x, y| y.0.cmp(&x.0));
        for (_, ev) in evs {
            match ev {
                Ev::Defer(st) => {
                    self.stmt(&st, src);
                    if self.terminated {
                        return;
                    }
                }
                Ev::Alloc(a) => self.free_scope_alloc(&a),
            }
        }
    }

    // ── closure capture detection ─────────────────────────────────────────

    /// Find the outer locals a lambda body references (its free variables) — the
    /// closure captures — as `(name, slot, type)` read from the live enclosing
    /// scope. Excludes the lambda's own params and any locals the body declares.
    fn detect_captures(
        &self,
        body: &Stmt,
        params: &[Span],
        src: &str,
    ) -> Vec<(String, Value, IrType)> {
        let mut bound: HashSet<String> = params.iter().map(|p| p.text(src).to_string()).collect();
        let mut seen: HashSet<String> = HashSet::new();
        let mut caps: Vec<(String, Value, IrType)> = Vec::new();
        self.caps_stmt(body, src, &mut bound, &mut seen, &mut caps);
        caps
    }

    fn caps_stmt(
        &self,
        s: &Stmt,
        src: &str,
        bound: &mut HashSet<String>,
        seen: &mut HashSet<String>,
        caps: &mut Vec<(String, Value, IrType)>,
    ) {
        match s {
            Stmt::Block { stmts, .. } => {
                for st in stmts {
                    self.caps_stmt(st, src, bound, seen, caps);
                }
            }
            Stmt::Local { name, init, .. } => {
                if let Some(e) = init {
                    self.caps_expr(e, src, bound, seen, caps);
                }
                bound.insert(name.text(src).to_string());
            }
            Stmt::Locals { decls, .. } => {
                for d in decls {
                    self.caps_stmt(d, src, bound, seen, caps);
                }
            }
            Stmt::Expr { expr, .. } => self.caps_expr(expr, src, bound, seen, caps),
            Stmt::Return { value: Some(e), .. } => self.caps_expr(e, src, bound, seen, caps),
            Stmt::If {
                cond, then, els, ..
            } => {
                self.caps_expr(cond, src, bound, seen, caps);
                self.caps_stmt(then, src, bound, seen, caps);
                if let Some(e) = els {
                    self.caps_stmt(e, src, bound, seen, caps);
                }
            }
            Stmt::While { cond, body, .. } | Stmt::DoWhile { cond, body, .. } => {
                self.caps_expr(cond, src, bound, seen, caps);
                self.caps_stmt(body, src, bound, seen, caps);
            }
            Stmt::For {
                init,
                init_extra,
                cond,
                update,
                update_extra,
                body,
                ..
            } => {
                if let Some(i) = init {
                    self.caps_stmt(i, src, bound, seen, caps);
                }
                for s in init_extra {
                    self.caps_stmt(s, src, bound, seen, caps);
                }
                if let Some(c) = cond {
                    self.caps_expr(c, src, bound, seen, caps);
                }
                if let Some(u) = update {
                    self.caps_expr(u, src, bound, seen, caps);
                }
                for u in update_extra {
                    self.caps_expr(u, src, bound, seen, caps);
                }
                self.caps_stmt(body, src, bound, seen, caps);
            }
            Stmt::ForEach {
                name, iter, body, ..
            } => {
                self.caps_expr(iter, src, bound, seen, caps);
                bound.insert(name.text(src).to_string());
                self.caps_stmt(body, src, bound, seen, caps);
            }
            // IT-T2 (R8): a yielded expression can reference caller locals (a
            // lambda body could contain a `yield return capturedVar`), so flow
            // its value through capture analysis exactly as `Stmt::Return` does.
            // `yield break;` references nothing.
            Stmt::YieldReturn { value, .. } => self.caps_expr(value, src, bound, seen, caps),
            Stmt::YieldBreak { .. } => {}
            // A statement-scope mixin (MX-T1). Capture analysis (for a lambda
            // closing over caller locals) does NOT descend into a mixin body:
            // a lambda inside a mixin body is GATED in MX-T3 (mixins.md §6), and
            // the pre-MX-T1 local mixin (`Stmt::LocalFunction`) was likewise not
            // descended into here. Intentional no-op for behavior preservation.
            Stmt::MixinDecl { .. } => {}
            _ => {}
        }
    }

    /// N15: a lambda that names `this` or an instance member captures `this`.
    fn caps_this(&self, seen: &mut HashSet<String>, caps: &mut Vec<(String, Value, IrType)>) {
        if let Some((slot, ty)) = self.this_slot.clone()
            && matches!(ty, IrType::Ref(_))
            && seen.insert("this".to_string())
        {
            caps.push(("this".to_string(), slot, ty));
        }
    }

    fn caps_expr(
        &self,
        e: &Expr,
        src: &str,
        bound: &mut HashSet<String>,
        seen: &mut HashSet<String>,
        caps: &mut Vec<(String, Value, IrType)>,
    ) {
        match e {
            Expr::Ident(s) => {
                let n = s.text(src);
                if !bound.contains(n)
                    && !seen.contains(n)
                    && let Some((slot, ty)) = self.lookup(n)
                {
                    seen.insert(n.to_string());
                    caps.push((n.to_string(), slot, ty));
                } else if !bound.contains(n)
                    && self.lookup(n).is_none()
                    && (matches!(self.bare_member(n), Some(BareName::Field | BareName::Property))
                        || self.cur_type.is_some_and(|id| self.structs.methods[id.0 as usize].contains_key(n)))
                {
                    self.caps_this(seen, caps);
                }
            }
            Expr::This(_) => self.caps_this(seen, caps),
            Expr::Paren { inner, .. } => self.caps_expr(inner, src, bound, seen, caps),
            Expr::Unary { operand, .. }
            | Expr::Prefix { operand, .. }
            | Expr::PostInc { operand, .. }
            | Expr::PostDec { operand, .. } => self.caps_expr(operand, src, bound, seen, caps),
            Expr::Member { base, .. } => self.caps_expr(base, src, bound, seen, caps),
            Expr::Binary { lhs, rhs, .. } => {
                self.caps_expr(lhs, src, bound, seen, caps);
                self.caps_expr(rhs, src, bound, seen, caps);
            }
            Expr::Assign { target, value, .. } => {
                self.caps_expr(target, src, bound, seen, caps);
                self.caps_expr(value, src, bound, seen, caps);
            }
            Expr::Ternary {
                cond, then, els, ..
            } => {
                self.caps_expr(cond, src, bound, seen, caps);
                self.caps_expr(then, src, bound, seen, caps);
                self.caps_expr(els, src, bound, seen, caps);
            }
            Expr::Cast { operand, .. } => self.caps_expr(operand, src, bound, seen, caps),
            Expr::Call { callee, args, .. }
            | Expr::Index {
                base: callee, args, ..
            }
            // A mixin call (MX-T1) mirrors the old `Call` it replaced for
            // capture analysis: walk callee + args so a lambda closing over a
            // caller local used in a `Foo!(localVar)` arg still records the
            // capture. `type_args` are types, not captured values. (MX-T3 may
            // refine this when mixin bodies become first-class.)
            | Expr::MixinCall {
                callee, args, ..
            } => {
                self.caps_expr(callee, src, bound, seen, caps);
                for a in args {
                    self.caps_expr(a, src, bound, seen, caps);
                }
            }
            _ => {}
        }
    }

    // ── expressions ───────────────────────────────────────────────────────

    /// N15: `scope => obj.Method` / `new => Method` (no parameters, a name
    /// that is a method): a method reference, as without `scope`/`new` — a
    /// bound reference needs no allocation (its target is the object).
    fn alloc_method_ref<'e>(&self, e: &'e Expr, src: &str) -> Option<&'e Expr> {
        let Expr::Prefix { kw: PrefixKw::New | PrefixKw::Scope, operand, .. } = e else { return None };
        let Expr::Lambda { params, body, .. } = &**operand else { return None };
        let Stmt::Expr { expr, .. } = &**body else { return None };
        if !params.is_empty() {
            return None;
        }
        let has = |mut id: Option<StructId>, n: &str| {
            while let Some(i) = id {
                if self.structs.methods[i.0 as usize].contains_key(n) {
                    return true;
                }
                id = self.structs.bases[i.0 as usize];
            }
            false
        };
        let ok = match expr {
            Expr::Ident(n) => {
                let n = n.text(src);
                self.lookup(n).is_none() && self.bare_member(n).is_none() && has(self.cur_type, n)
            }
            Expr::Member { base, name, conditional: false, .. } => {
                has(self.expr_struct_id(&**base, src), name.text(src))
            }
            _ => false,
        };
        if ok && let Some(n) = self.structs.lambda_names.get(&operand.span()) {
            self.structs.method_ref_lambdas.borrow_mut().insert(n.clone());
        }
        ok.then_some(expr)
    }

    fn expr(&mut self, e: &Expr, src: &str) -> (Value, IrType) {
        if let Some(inner) = self.alloc_method_ref(e, src) {
            return self.expr(inner, src);
        }
        match e {
            Expr::Int(s) => (Value::int(parse_int(s.text(src)), IrType::I64), IrType::I64),
            Expr::Float(s) => (
                Value::float(parse_float(s.text(src)), IrType::F64),
                IrType::F64,
            ),
            Expr::Bool(s) => (Value::bool(s.text(src) == "true"), IrType::Bool),
            Expr::Char(s) => (
                Value::int(decode_char_literal(s.text(src)), IrType::U8),
                IrType::U8,
            ),
            Expr::Null(_) => (Value::Const(Const::Null), IrType::Ptr),
            Expr::Str(s) => (Value::str(decode_string_literal(s.text(src))), IrType::Ptr),
            // `$"…{expr}…"` → a freshly-`new`'d `String` with each literal run and
            // each hole's value appended (via the type-matched `String.Append`).
            Expr::Interp { parts, .. } => self.lower_interp(parts, src),
            // `sizeof(T)` → the type's byte size, an `int` (I64). A value struct
            // defers to the IR `SizeOf` (LLVM's DataLayout — the same size `new`
            // allocates); scalars and references are constant-sized (a class
            // reference is pointer-sized).
            Expr::SizeOf { ty, .. } => {
                let it = lower_ty_env(ty, src, self.structs, self.env);
                (self.size_of_ty(it), IrType::I64)
            }
            // `typeof(T)` (RF-T4) → the address of T's per-type `%struct.Type`
            // constant (`type_global_name(prefix)`), typed `Ref(Type)` so the
            // metatype's instance methods (`.GetName()` / `.GetTypeId()` / …)
            // resolve on the corlib `Type` struct. Resolution mirrors
            // `new_class_id`: `lower_ty_env` handles bare class names AND generic
            // applications (`Box<int32>` → its monomorph). Only a user-declared
            // class (`StructKind::Ref`) gets a Type global — a primitive operand,
            // an unresolved generic param, or (degenerate) a missing corlib `Type`
            // lower to the never-null `__newbf_type_unknown` sentinel (no
            // diagnostic sink at lowering — reflection.md §5.2 / §6).
            Expr::TypeOf { ty, .. } => self.lower_typeof(ty, src),
            // An anonymous lambda lowers to the address of the free function it
            // was emitted as. If it captures outer locals it becomes a *closure*:
            // allocate a heap env `[code_ptr | cap0 | cap1 …]` (8-byte slots),
            // store the code pointer + each captured value, and the lambda value
            // is the env pointer. Non-capturing ⇒ the bare code pointer. The
            // captures (name, type) are recorded for the emit pass.
            Expr::Lambda {
                span, params, body, ..
            } => {
                let Some(name) = self.structs.lambda_names.get(span).cloned() else {
                    return (undef(IrType::I64), IrType::I64);
                };
                let caps = self.detect_captures(body, params, src);
                let by_ref = lambda_captures_by_ref(*span, src);
                if by_ref {
                    self.structs.lambda_by_ref.borrow_mut().insert(name.clone());
                }
                self.structs.lambda_captures.borrow_mut().insert(
                    name.clone(),
                    caps.iter().map(|(n, _, t)| (n.clone(), *t)).collect(),
                );
                let code = self.fb.global_addr(name);
                if caps.is_empty() {
                    // Non-capturing: a bare code `Ptr`. It coerces to
                    // `Func${code, target=null}` only when it crosses a
                    // `Func$`-typed slot/param/return boundary (`coerce`, §5.4).
                    return (code, IrType::Ptr);
                }
                // Capturing: build a `Func$` value. The env (`target`) holds ONLY
                // the captures (no leading code-pointer slot, FV-T3); each capture
                // is stored at index `i`. `emit_closure` reads them back at
                // `$self[i]`.
                // N14: word 0 is `CLOSURE_ENV_MAGIC` (so `delete` can tell an
                // owned env from a bound object); capture `i` is word `i + 1`.
                let words = caps.len() as i128 + 1;
                // N14: the env is named by the lambda's site, so a leaked
                // closure is reported as `<function> @ file:line`.
                let env = self.heap_alloc(
                    Value::int(words * 8, IrType::I64),
                    AllocKind::Raw,
                    IrType::Ptr,
                    Some((*span, src)),
                );
                self.fb.store(env.clone(), Value::int(CLOSURE_ENV_MAGIC, IrType::I64));
                self.last_closure_env = Some(env.clone());
                for (i, (_n, slot, ty)) in caps.iter().enumerate() {
                    let dst = self.fb.elem_addr(
                        env.clone(),
                        IrType::Ptr,
                        Value::int(i as i128 + 1, IrType::I64),
                    );
                    // N13: `[&]` stores the local's address, not its value.
                    let val = if by_ref { slot.clone() } else { self.fb.load(slot.clone(), *ty) };
                    self.fb.store(dst, val);
                }
                // `Func$ {code = global_addr($lambdaN), target = env}`, built in a
                // fresh alloca co-located with the captures (SSA-dominance safe,
                // §5.6) and returned as the loaded value-struct.
                // N15: the `$Func` target is the env + 1 (low bit set): a
                // closure env is told from a bound method's object without
                // reading either (the object may already be deleted).
                let tagged = self.fb.elem_addr(env, IrType::U8, Value::int(1, IrType::I64));
                let fv = self.build_func_value(code, tagged);
                (fv, IrType::Struct(self.structs.func_struct))
            }
            Expr::Paren { inner, .. } => self.expr(inner, src),
            // A tuple literal `(a, b, …)` builds its synthetic value struct. With
            // no target the shape is inferred from the element types; a tuple-typed
            // local/return target-types it (so `(int32,int32) t = (3,4)` coerces the
            // i64 literals to the i32 fields) via the `Stmt::Local`/`Return` paths.
            Expr::Tuple { elems, .. } => self
                .build_tuple(None, elems, src)
                .unwrap_or((undef(IrType::I64), IrType::I64)),
            // Object/collection initializer with no target (`new T() { … }` or
            // `Type { … }`): the base supplies the object; `.{ … }` needs a target
            // (handled in `Stmt::Local`), so without one it degrades to the base.
            Expr::Initializer { base, entries, .. } => self.lower_initializer(base, entries, None, src),
            Expr::Ident(s) => match self.lookup(s.text(src)) {
                Some((slot, ty)) => (self.fb.load(slot, ty), ty),
                None => match self.bare_member(s.text(src)) {
                    // N4: a bare field name means `this.name` (Beef's rule).
                    Some(BareName::Field | BareName::Property) => {
                        self.expr(&implicit_this_member(*s), src)
                    }
                    Some(BareName::Static(sym, ty)) => {
                        let a = self.fb.global_addr(sym);
                        (self.fb.load(a, ty), ty)
                    }
                    None => match self.bare_method_ref(s.text(src)) {
                        Some(r) => r,
                        None => {
                            self.unresolved_name(*s, src);
                            (undef(IrType::I64), IrType::I64)
                        }
                    },
                },
            },
            Expr::This(_) => match self.this_slot.clone() {
                Some((slot, ty)) => (self.fb.load(slot, ty), ty),
                None => (undef(IrType::Ptr), IrType::Ptr),
            },
            Expr::Unary { op, operand, .. } => self.unary(*op, operand, src),
            Expr::PostInc { operand, .. } => self.incdec(operand, 1, false, src),
            Expr::PostDec { operand, .. } => self.incdec(operand, -1, false, src),
            Expr::Binary {
                op: AstBin::Case,
                lhs,
                rhs,
                ..
            } => self.case_test(lhs, rhs, src),
            Expr::Binary {
                op: AstBin::NullCoalesce,
                lhs,
                rhs,
                ..
            } => self.null_coalesce(lhs, rhs, src),
            // `obj is T` / `obj as T`: the RHS names a *type*, not a value, so they
            // must be handled before the generic `binary` (which would evaluate it).
            Expr::Binary {
                op: AstBin::Is,
                lhs,
                rhs,
                ..
            } => self.lower_is(lhs, rhs, src),
            Expr::Binary {
                op: AstBin::As,
                lhs,
                rhs,
                ..
            } => self.lower_as(lhs, rhs, src),
            Expr::Binary { op, lhs, rhs, .. } => self.binary(*op, lhs, rhs, src),
            Expr::Ternary {
                cond, then, els, ..
            } => self.ternary(cond, then, els, src),
            Expr::Assign {
                op, target, value, ..
            } => self.assign(*op, target, value, src),
            Expr::Call { span, callee, args } => {
                // N14: `Enum.GetMaxValue<E>()`, `GetMinValue<E>()` and
                // `GetCount<E>()` of an int-backed enum are constants.
                if args.is_empty()
                    && let Some((en, which)) = enum_intrinsic_call(callee, src, self.structs)
                {
                    let cases = &self.structs.enums[&en];
                    let ty = self.structs.ty_of(&en).unwrap_or(I32);
                    let v = match which {
                        "GetMaxValue" => cases.values().copied().max().unwrap_or(-1),
                        "GetMinValue" => cases.values().copied().min().unwrap_or(0),
                        _ => return (Value::int(cases.len() as i128, IrType::I64), IrType::I64),
                    };
                    return (Value::int(v as i128, ty), ty);
                }
                // N14: `e.HasFlag(f)` of an int-backed enum: `(e & f) == f`,
                // `f` resolved against `e`'s enum.
                if let Expr::Member { base, name, .. } = &**callee
                    && name.text(src) == "HasFlag"
                    && args.len() == 1
                    && let Some(en) = self.enum_of_expr(base, src)
                    && self.structs.enums.contains_key(&en)
                {
                    let (x, xt) = self.expr(base, src);
                    let (f, ft) = self.expr_enum_hinted(&args[0], Some(&en), src);
                    let x = self.coerce(x, xt, IrType::I64);
                    let f = self.coerce(f, ft, IrType::I64);
                    let m = self.fb.bin(IrBin::And, x, f.clone(), IrType::I64);
                    return (self.fb.cmp(CmpPred::Eq, m, f), IrType::Bool);
                }
                // N4/DE-T3a: invoke-all — `e.N(args)`, bare `N(args)` inside
                // the type, or `….N.Invoke(args)` on an `event` field.
                if let Some(r) = self.try_lower_event_invoke(callee, args, src) {
                    return r;
                }
                // N4: a bare call of an instance method of the enclosing class
                // (or a base) means `this.Name(args)`.
                if let Expr::Ident(s) = &**callee
                    && self.bare_instance_method(s.text(src))
                {
                    let call = Expr::Call {
                        span: *span,
                        callee: Box::new(implicit_this_member(*s)),
                        args: args.clone(),
                    };
                    return self.expr(&call, src);
                }
                // N8: `mOp(a, b)` inside the type — a bare call of a
                // `function R(P)` field (instance or static): load the code
                // pointer and call through it (it used to emit a direct call
                // to a symbol named after the field, failing at link time).
                if let Expr::Ident(s) = &**callee
                    && let n = s.text(src)
                    && self.lookup(n).is_none()
                    && !self.methods.contains_key(n)
                    && !self.local_fns.contains_key(n)
                    && !self.fn_sigs.contains_key(n)
                    && matches!(self.bare_member(n), Some(BareName::Field | BareName::Static(..)))
                    && let Some(Some((ret, ptys))) = self.structs.field_fn_sigs.get(n).cloned()
                    && ptys.len() == args.len()
                {
                    let (fp, _) = self.expr(callee, src);
                    // The uniform function-value convention: `code(target,
                    // args…)` — a field holds a bare code pointer (a `$mref$`
                    // thunk or a non-capturing lambda), so the target is null.
                    let mut call_args = vec![Value::Const(Const::Null)];
                    for (a, &p) in args.iter().zip(&ptys) {
                        let (v, t) = self.arg_value(a, src);
                        call_args.push(self.coerce(v, t, p));
                    }
                    let r = self.fb.call_indirect(fp, call_args, ret);
                    return (r, ret);
                }
                // N13: `uint8(x)` — a primitive type called like a function is
                // a cast, as upstream (`uint8((v & 0xFF000000) >> 24)`).
                if let Expr::Ident(s) = &**callee
                    && let n = s.text(src)
                    && args.len() == 1
                    && (prim_struct_name(n).is_some() || matches!(n, "char8" | "char16" | "char32"))
                    && self.lookup(n).is_none()
                    && !self.methods.contains_key(n)
                {
                    let (v, t) = self.expr(&args[0], src);
                    let to = primitive(n);
                    return (self.coerce(v, t, to), to);
                }
                // N8: `Pt(1, 2)` — calling a value-struct type by name constructs
                // it (as upstream; the same as `Pt p = .(1, 2)`). A class called
                // that way is a diagnostic (it needs `new`/`scope`), never a call
                // to an undefined symbol `C` that fails only at link time.
                if let Expr::Ident(s) = &**callee
                    && let n = s.text(src)
                    && self.lookup(n).is_none()
                    && !self.methods.contains_key(n)
                    && !self.local_fns.contains_key(n)
                    && !self.fn_sigs.contains_key(n)
                    && let Some(t) = self.structs.ty_of(n)
                {
                    match t {
                        IrType::Struct(id) => return self.construct_value_struct(id, args, src),
                        _ => {
                            self.diag_at(
                                *s,
                                src,
                                &format!(
                                    "`{n}(…)` calls a class like a function; write `new {n}(…)` or `scope {n}(…)`"
                                ),
                            );
                            return (undef(IrType::I64), IrType::I64);
                        }
                    }
                }
                // N8: a generic method called without type arguments
                // (`Max(a, b)`): infer them from the arguments, exactly as the
                // collector did, unless an ordinary method of that name is in
                // reach (it wins, as a non-generic overload does upstream).
                if let Some(r) = self.try_inferred_generic_call(callee, args, src) {
                    return r;
                }
                // Generic-method call `Name<Args>(args)`: resolve to the mangled
                // monomorph emitted during lowering and call it directly.
                if let Expr::Generic {
                    base, args: targs, ..
                } = &**callee
                    && let Some(mname) = generic_callee_name(base, src)
                {
                    if let Some(r) = self.lower_generic_call(base, mname, targs, args, src) {
                        return r;
                    }
                    // No generic-method monomorph resolved (an unsupported instance
                    // receiver or an absent key): fall through so a same-named
                    // *non-generic* member call still has a chance, and otherwise
                    // the ordinary unresolved-call path yields a clean default —
                    // never a dangling call to a symbol that was never emitted.
                }
                // Null-conditional call `a?.M(args)`: null-guard the whole call
                // (the result is the method's default when `a` is null).
                if let Expr::Member {
                    base,
                    name,
                    conditional: true,
                    ..
                } = &**callee
                {
                    return self.lower_conditional_call(base, name.text(src), args, src);
                }
                // Method call on a receiver: `obj.Method(args)` / `this.M(args)`.
                if let Expr::Member { base, name, .. } = &**callee {
                    // CB-T3: inside a `[Comptime, EmitGenerator]` body, rewrite
                    // `Compiler.EmitTypeBody(text)` to the host emit shim
                    // `__newbf_ct_emit(<owner-id literal>, text.Ptr, text.Len)`.
                    if let Some(r) =
                        self.try_lower_emit_type_body(base, name.text(src), args, src)
                    {
                        return r;
                    }
                    // `Enum.Case(payload)` for a payload enum constructs its struct.
                    if let Some(r) = self.try_enum_construct(base, name.text(src), args, src) {
                        return r;
                    }
                    // N13: `s.this(args)` runs a value struct's constructor on
                    // `s` in place (`s = S(args)`).
                    if name.text(src) == "this"
                        && let Some((addr, IrType::Struct(id))) = self.lvalue(base, src)
                        && matches!(self.structs.kinds[id.0 as usize], StructKind::Value)
                    {
                        let (v, t) = self.construct_value_struct(id, args, src);
                        let v = self.coerce(v, t, IrType::Struct(id));
                        self.fb.store(addr, v);
                        return (Value::Const(Const::Undef(IrType::Void)), IrType::Void);
                    }
                    return self.lower_method_call(base, name.text(src), args, src);
                }
                // Target-typed `.Case(payload)` — a payload-enum case shorthand.
                if let Expr::DotIdent { name, .. } = &**callee
                    && let Some(r) = self.try_enum_construct_dot(name.text(src), args, src)
                {
                    return r;
                }
                // TA-4 fork (§3.7, mirrors the TA-3 `lower_method_call` fork): a
                // bare-name / free-fn / local-fn / fn-value call whose callee is an
                // `Ident` and that has a target-typed dot-form arg (`.(…)` / `.{ }`
                // / `.Case[(…)]`) diverts to the pending-aware lowerer. The hot path
                // (no pending args, or a non-`Ident` callee) runs the eager
                // `arg_vals` loop below verbatim — byte-identical to pre-TA-4.
                if let Expr::Ident(s) = &**callee
                    && args.iter().any(|a| arg_is_pending(a, src))
                {
                    return self.lower_ident_call_pending(Some(&**callee), s.text(src), args, src);
                }
                // N4: a bare same-type call with an inline lambda argument
                // target-types the lambda from the callee's `function`/delegate
                // param — when the name has a single candidate (with overloads
                // the pick needs the arg types, which need the lambda typed).
                if let Expr::Ident(s) = &**callee
                    && self.lookup(s.text(src)).is_none()
                    && let Some(cands) = self.methods.get(s.text(src))
                    && cands.len() == 1
                {
                    let sigs = cands[0].param_fn_sigs.clone();
                    self.record_inline_lambda_sigs(&sigs, args);
                }
                let arg_vals: Vec<(Value, IrType)> =
                    args.iter().map(|a| self.arg_value(a, src)).collect();
                if let Expr::Ident(s) = &**callee {
                    let name = s.text(src);
                    // A local (nested) function in scope → a direct call to its
                    // emitted `$localfn{N}` symbol, args coerced to its params.
                    if let Some((sym, ret, ptys, envv)) = self.local_fns.get(name).cloned() {
                        let mut call_args: Vec<Value> = vec![envv];
                        call_args.extend(arg_vals
                            .into_iter()
                            .enumerate()
                            .map(|(i, (v, t))| self.coerce(v, t, ptys.get(i).copied().unwrap_or(t))));
                        return (self.fb.call(sym, call_args, ret), ret);
                    }
                    // A function-value local/param (`function R(P) f`): `f(args)`
                    // is the ONE uniform call shape (§5.3). `f` holds a `$Func`
                    // value-struct; load its `code` and `target`, then
                    // `call_indirect(code, [target, args…])`. No branch on
                    // closure-ness — `target` (env or `null`) is always param 0;
                    // the callee's `$self` ignores a `null` target.
                    if let Some((ret, ptys)) = self.fn_sigs.get(name).cloned()
                        && let Some((slot, _)) = self.lookup(name)
                    {
                        let fid = self.structs.func_struct;
                        let code = {
                            let a = self.fb.field_addr(slot.clone(), fid, 0);
                            self.fb.load(a, IrType::Ptr)
                        };
                        let target = {
                            let a = self.fb.field_addr(slot, fid, 1);
                            self.fb.load(a, IrType::Ptr)
                        };
                        let mut call_args: Vec<Value> = vec![target];
                        for (i, (v, t)) in arg_vals.into_iter().enumerate() {
                            let pt = ptys.get(i).copied().unwrap_or(t);
                            call_args.push(self.coerce(v, t, pt));
                        }
                        // LLVM builds the indirect-call type from the *args*, not
                        // the callee signature (§1), so an arity drift is
                        // verify-clean — assert it here instead.
                        debug_assert_eq!(
                            call_args.len(),
                            ptys.len() + 1,
                            "function-value call arity drift for `{name}`: {} args vs {} params + $self",
                            call_args.len(),
                            ptys.len()
                        );
                        return (self.fb.call_indirect(code, call_args, ret), ret);
                    }
                    // Sibling interface dispatch inside a DEFAULT interface-method
                    // body (IT-T6, itables.md §5 T6 / §7). When the enclosing
                    // `this` is an interface value (`Ref(iface_id)`, since IT-T6
                    // lowers a default body with `this : Ref(iface_id)`), a bare
                    // call `A(args)` to another interface method (`A` in
                    // `imethods[iface]`) must dispatch through `this`'s interface
                    // vtable — NOT a direct call, since an abstract sibling has no
                    // direct symbol. Route it to the same interface-dispatch path
                    // as `this.A(args)` would take. (`this` loads as the body
                    // pointer; `emit_iface_dispatch` returns `None` if `name`
                    // isn't an interface slot, so a non-interface bare call inside
                    // such a body falls through unchanged.)
                    if let Some((slot, ty @ IrType::Ref(id))) = self.this_slot.clone()
                        && matches!(self.structs.kinds[id.0 as usize], StructKind::Interface)
                    {
                        let this_v = self.fb.load(slot, ty);
                        if let Some(r) = self.emit_iface_dispatch(this_v, id, name, arg_vals.clone())
                        {
                            return r;
                        }
                    }
                    // Resolve among the same-type overloads by argument type
                    // (`this`-less candidates — statics and free fns; an instance
                    // method's leading `this` won't match here, so a bare call
                    // reaches it only via `this.M(..)`). Coercion then makes each
                    // arg exactly the param type. No match → a defaulted external.
                    let arg_tys: Vec<IrType> = arg_vals.iter().map(|(_, t)| *t).collect();
                    let resolved = self
                        .methods
                        .get(name)
                        .and_then(|cands| pick_overload_dflt(cands, &arg_tys, false))
                        .cloned()
                        .or_else(|| self.outer_static_sig(name, &arg_tys));
                    if let Some(sig) = resolved {
                        let given = arg_vals.len();
                        // Same-type call (incl. recursion). A `params T[]` callee
                        // packs the overflow args into a `T[]`; otherwise each arg
                        // coerces to its param type positionally.
                        let coerced: Vec<Value> = if let Some(elem) = sig.variadic {
                            self.pack_variadic_args(&sig.params, elem, arg_vals)
                        } else {
                            arg_vals
                                .into_iter()
                                .enumerate()
                                .map(|(i, (v, t))| self.coerce(v, t, sig.params[i]))
                                .collect()
                        };
                        let mut coerced = coerced;
                        self.append_defaults(&sig, given, &mut coerced);
                        let r = self.fb.call(sig.full_name, coerced, sig.ret);
                        (r, sig.ret)
                    } else {
                        // N12: an unresolved / arity-mismatched bare name is a
                        // diagnostic. It used to become a call to an external
                        // symbol of that name, which on a static target (ROSLIN's
                        // JIT resolves from a fixed table) failed only at run
                        // time. Outside symbols are named only by `extern` /
                        // `[LinkName]` declarations.
                        self.diag_at(*s, src, &unknown_call_msg(name, self.methods.contains_key(name)));
                        let _ = arg_vals;
                        (zero_of(IrType::I64), IrType::I64)
                    }
                } else {
                    (undef(IrType::I64), IrType::I64)
                }
            }
            // A mixin call `Name!(args)` / `scope::Name!(args)` /
            // `Name!<T>(args)`. MX-T3: try the real SPLICE first (`expand_mixin`).
            // It returns `Some` only for the v1-supported shapes (mixins.md §3.8)
            // and `None` for everything else (generic, lambda-in-body, place-
            // yield, var-write-back, cross-file, …) — every shape `Mixins.bf`
            // uses — which then falls through to the EXISTING verifiable path: the
            // synthetic `Expr::Call` the pre-MX-T1 parse took (the `!`/`::`/
            // `<T>` recombined exactly as before), keeping `Mixins.bf` verify-
            // clean (R7). This arm is reached with NO call-site target (a bare
            // sub-expression), so a value mixin infers its result type from the
            // trailing yield; a targeted position (`Local`/`Return`/typed arg)
            // routes through `lower_arg_targeted` with the slot type instead.
            Expr::MixinCall {
                span,
                callee,
                type_args,
                args,
                ..
            } => {
                if let Some(r) = self.expand_mixin(callee, type_args, args, None, false, src) {
                    return r;
                }
                let synthetic_callee: Expr = if type_args.is_empty() {
                    (**callee).clone()
                } else {
                    Expr::Generic {
                        span: *span,
                        base: callee.clone(),
                        args: type_args.clone(),
                    }
                };
                let synthetic = Expr::Call {
                    span: *span,
                    callee: Box::new(synthetic_callee),
                    args: args.clone(),
                };
                self.expr(&synthetic, src)
            }
            // N13: `new`/`scope` of a lambda (`scope [&] (a) => …`) is the
            // lambda itself: its closure env is the allocation.
            Expr::Prefix {
                kw: PrefixKw::New | PrefixKw::Scope,
                operand,
                ..
            } if matches!(lambda_core(operand), Expr::Lambda { .. }) => {
                self.last_closure_env = None;
                let r = self.expr(operand, src);
                // N14: a `scope` lambda's env is freed at the end of the scope.
                if matches!(e, Expr::Prefix { kw: PrefixKw::Scope, .. })
                    && let Some(env) = self.last_closure_env.take()
                    && !self.scope_allocs.is_empty()
                {
                    let slot = self.fb.entry_null_slot();
                    self.fb.store(slot.clone(), env);
                    if let Some((_, frame)) = self.scope_allocs.last_mut() {
                        frame.push(ScopeAlloc::RawSlot { slot, bind_slot: None });
                    }
                }
                r
            }
            // Heap allocation / free.
            Expr::Prefix {
                kw: PrefixKw::New,
                operand,
                span,
                ..
            } => {
                // N11: `new T[n]*` is a raw block of `n` elements with no
                // length header (upstream's pointer allocation); `delete p`
                // frees it as it is. The parser keeps the `*` only in the span.
                let tail = src
                    .get(operand.span().hi as usize..span.hi as usize)
                    .unwrap_or("");
                if tail.trim_start().starts_with('*')
                    && let Expr::Index { base, args, .. } = &**operand
                    && let Some(len) = args.first()
                    && let Some(elem) = self.array_elem_ty(base, src)
                {
                    let (lv, lt) = self.expr(len, src);
                    let n = self.coerce(lv, lt, IrType::I64);
                    let esz = self.size_of_ty(elem);
                    let bytes = self.fb.bin(IrBin::Mul, n, esz, IrType::I64);
                    let p = self.heap_alloc(bytes, AllocKind::Raw, IrType::Ptr, Some((len.span(), src)));
                    return (p, IrType::Ptr);
                }
                if tail.trim_start().starts_with('*') {
                    self.diag_at(*span, src, "this pointer allocation is not supported (only `new T[n]*`)");
                    return (undef(IrType::Ptr), IrType::Ptr);
                }
                if let Some(r) = self.value_struct_alloc(operand, false, src) {
                    return r;
                }
                self.lower_new(operand, src)
            }
            // `scope T(args)` — allocate with the enclosing block's lifetime:
            // heap-allocate like `new` (ctor + field defaults run), then register
            // the instance for an automatic dtor+free at scope exit, so it's
            // freed without a manual `delete`.
            Expr::Prefix {
                kw: PrefixKw::Scope,
                operand,
                ..
            } => {
                if let Some(r) = self.value_struct_alloc(operand, true, src) {
                    return r;
                }
                let (v, t) = self.lower_new(operand, src);
                // MS-T4: auto-free at scope exit on EVERY edge. Split by dominance
                // so each alloc is tracked in exactly one mechanism (never both —
                // double-free; never zero — leak):
                //   * the alloc DOMINATES the frame exit (it ran at statement level
                //     in the frame's entry block) → record `Direct(v)`, freed
                //     directly (its SSA value provably dominates every exit);
                //   * it does NOT dominate (inside an `if` branch / nested sub-
                //     expression) → allocate an entry-block null-init slot, store
                //     the object pointer into it here on the allocating path, and
                //     record `Slot` — every exit frees it only if the slot is
                //     non-null. This satisfies SSA dominance (R9): the original
                //     `new` value never crosses a block edge; only the slot pointer
                //     (entry-block, dominates) and the loaded ptr-or-null do.
                let cur = self.fb.current_block();
                if let IrType::Ref(id) = t {
                    let entry = self.scope_allocs.last().map(|(e, _)| *e);
                    if let Some(entry) = entry {
                        if cur == entry {
                            if let Some((_, frame)) = self.scope_allocs.last_mut() {
                                frame.push(ScopeAlloc::Direct {
                                    val: v.clone(),
                                    id,
                                    bind_slot: None,
                                });
                            }
                        } else {
                            let slot = self.fb.entry_null_slot();
                            self.fb.store(slot.clone(), v.clone());
                            if let Some((_, frame)) = self.scope_allocs.last_mut() {
                                frame.push(ScopeAlloc::Slot {
                                    slot,
                                    id,
                                    bind_slot: None,
                                });
                            }
                        }
                    }
                }
                (v, t)
            }
            Expr::Prefix {
                kw: PrefixKw::Delete,
                operand,
                ..
            } => self.lower_delete(operand, src),
            // Null-conditional member read `a?.field`: evaluate `a` once and
            // null-guard the field load (yields the field's default when null).
            Expr::Member {
                base,
                name,
                conditional: true,
                ..
            } => self.lower_conditional_member(base, name.text(src), src),
            // Member read (`obj.field` / `ref.field`): load the resolved field;
            // degrade if the base isn't a known struct/reference place.
            Expr::Member { base, name, .. } => {
                // N14: `e.Underlying` of an int-backed enum value is its value.
                if name.text(src) == "Underlying"
                    && let Some(en) = self.enum_of_expr(base, src)
                    && self.structs.enums.contains_key(&en)
                {
                    return self.expr(base, src);
                }
                // An array's `Count`/`Length`: the length sits in the 8 bytes just
                // before the elements pointer, so load `ptr[-1]` (an `int`).
                if let Some(r) = self.try_array_count(base, name.text(src), src) {
                    r
                }
                // A payloadless payload-enum case (`IntOpt.None`) constructs its
                // tagged-union struct; a plain int-backed `Enum.Case` is a constant.
                else if let Some(r) = self.try_enum_construct(base, name.text(src), &[], src) {
                    r
                } else if let Some(r) = self.try_enum_const(base, name.text(src), src) {
                    r
                } else {
                    match self.lvalue(e, src) {
                        Some((ptr, ty)) => (self.fb.load(ptr, ty), ty),
                        // Not a storable field — try a computed property getter,
                        // then a `Type.StaticMethod` reference (a function pointer).
                        None => {
                            if let Some(r) = self.try_property_get(base, name.text(src), src) {
                                r
                            } else if let Some(r) = self.try_method_ref(base, name.text(src), src) {
                                r
                            } else if let Some(r) =
                                self.try_bound_method_ref(base, name.text(src), src)
                            {
                                r
                            } else {
                                (undef(IrType::I64), IrType::I64)
                            }
                        }
                    }
                }
            }
            // Index read (`p[i]`): load the element at the computed address for a
            // pointer/array; otherwise a user indexer (`obj[i]` → `get_this`).
            Expr::Index { base, args, .. } => match self.lvalue(e, src) {
                Some((ptr, ty)) => (self.fb.load(ptr, ty), ty),
                None => self
                    .try_indexer_get(base, args, src)
                    .unwrap_or((undef(IrType::I64), IrType::I64)),
            },
            // Explicit cast `(T)expr` — evaluate the operand and `coerce` it to
            // the target type (the same machinery implicit coercions use:
            // int↔int width changes, int↔float, float width changes).
            Expr::Cast { ty, operand, .. } => {
                if let AstType::Var(sp) = ty {
                    self.diag_at(*sp, src, "the type of a `(.)` cast cannot be inferred here");
                    return (undef(IrType::I64), IrType::I64);
                }
                let (v, vt) = self.expr(operand, src);
                let to = lower_ty_env(ty, src, self.structs, self.env);
                (self.coerce(v, vt, to), to)
            }
            // Bare `.Case` (a `DotIdent`) — a payloadless payload-enum case
            // shorthand (`IntOpt x = .None`). Constructs the unique owning enum.
            Expr::DotIdent { name, .. } => self.dot_case_by_name(*name, src),
            // this/base, index, generic, cast, tuple, lambda, new/scope
            // prefixes, .Variant, named args — not lowered yet.
            _ => (undef(IrType::I64), IrType::I64),
        }
    }

    fn unary(&mut self, op: UnOp, operand: &Expr, src: &str) -> (Value, IrType) {
        // Prefix `++`/`--` mutate an lvalue, so resolve the slot directly
        // rather than evaluating the operand to a loaded rvalue first.
        match op {
            UnOp::PreInc => return self.incdec(operand, 1, true, src),
            UnOp::PreDec => return self.incdec(operand, -1, true, src),
            // N10: `&place` is the place's address (it lowered to `undef`).
            UnOp::AddrOf => {
                if let Some((addr, elem)) = self.lvalue(operand, src) {
                    self.last_addr_elem = Some(elem);
                    return (addr, IrType::Ptr);
                }
                self.diag_at(operand.span(), src, "cannot take the address of this expression");
                return (undef(IrType::Ptr), IrType::Ptr);
            }
            // N11: `*p` loads the pointee (`*((float*)&x)` included).
            UnOp::Deref => {
                if let Some(elem) = self.ptr_elem_of(operand, src) {
                    let (v, _) = self.expr(operand, src);
                    return (self.fb.load(v, elem), elem);
                }
            }
            _ => {}
        }
        let (v, t) = self.expr(operand, src);
        // Unary operator overloading: a user type may define a static one-arg
        // `operator -` / `operator !` / `operator ~`. (Binary `-` is also
        // `operator-`, but a one-param signature picks the unary form.)
        if matches!(t, IrType::Struct(_) | IrType::Ref(_))
            && let Some(sym) = unary_operator_symbol(op)
            && let Some(res) = self.try_unary_operator_overload(sym, v.clone(), t)
        {
            return res;
        }
        match op {
            UnOp::Pos => (v, t),
            // Negation and bit-complement are numeric (LLVM has no pointer
            // arithmetic op). `is_int()` includes `bool`. On a pointer /
            // aggregate / void there is no meaningful kernel lowering, so
            // yield a typed `undef` instead of an integer op that lies about
            // its result type.
            UnOp::Neg if t.is_float() => (self.fb.bin(IrBin::FSub, zero_of(t), v, t), t),
            UnOp::Neg if t.is_int() => (self.fb.bin(IrBin::Sub, zero_of(t), v, t), t),
            UnOp::BitNot if t.is_int() => (self.fb.bin(IrBin::Xor, v, Value::int(-1, t), t), t),
            UnOp::Neg | UnOp::BitNot => (undef(t), t),
            UnOp::Not => (self.fb.cmp(CmpPred::Eq, v, zero_of(t)), IrType::Bool),
            // `*deref` / `&addr-of` need pointer lvalues — later. (PreInc/
            // PreDec are handled above; PostInc/PostDec are separate exprs.)
            _ => (undef(t), t),
        }
    }

    /// `cond ? then : els` — short-circuiting (only the taken branch runs).
    /// Lowers like an `if`/`else` joined by a phi of the two results, each
    /// coerced (in its own predecessor block) to the common result type.
    fn ternary(&mut self, cond: &Expr, then: &Expr, els: &Expr, src: &str) -> (Value, IrType) {
        let (cv, cvt) = self.expr(cond, src);
        let cond_v = self.coerce_bool(cv, cvt);
        let then_b = self.fb.create_block("tern.then");
        let else_b = self.fb.create_block("tern.else");
        let join_b = self.fb.create_block("tern.join");
        self.fb.cond_br(cond_v, then_b, else_b);

        // Evaluate each arm in its block (an arm may itself branch, so the phi
        // predecessor is the block the arm *ends* in).
        self.switch(then_b);
        let (av, at) = self.expr(then, src);
        let then_end = self.fb.current_block();
        self.switch(else_b);
        let (bv, bt) = self.expr(els, src);
        let else_end = self.fb.current_block();

        // Coerce each result to the common type in its own block, then branch.
        let ty = common_type(at, bt);
        self.fb.switch_to(then_end);
        let a2 = self.coerce(av, at, ty);
        self.fb.br(join_b);
        self.fb.switch_to(else_end);
        let b2 = self.coerce(bv, bt, ty);
        self.fb.br(join_b);

        self.switch(join_b);
        let r = self.fb.phi(vec![(then_end, a2), (else_end, b2)], ty);
        (r, ty)
    }

    /// `a ?? b` — null-coalescing: the value of `a` if it isn't null, else `b`.
    /// Short-circuits (only evaluates `b` when `a` is null), so it's lowered like
    /// a `?:` keyed on `a == null` rather than as an eager binary op. `a` is
    /// evaluated once; both arms coerce to the common type and join via a phi.
    fn null_coalesce(&mut self, lhs: &Expr, rhs: &Expr, src: &str) -> (Value, IrType) {
        let (lv, lt) = self.expr(lhs, src);
        // N13: `n ?? d` on a `Nullable<T>` is its value when it has one, else
        // `d` (a `T`, or a `T?` when `d` is nullable too).
        if let Some(inner) = nullable_inner(self.structs, lt) {
            let (has, val) = self.nullable_parts(lv.clone(), lt);
            let lhs_b = self.fb.create_block("nc.lhs");
            let rhs_b = self.fb.create_block("nc.rhs");
            let join_b = self.fb.create_block("nc.join");
            self.fb.cond_br(has, lhs_b, rhs_b);
            self.switch(rhs_b);
            let (rv, rt) = self
                .lower_arg_targeted(inner, rhs, src)
                .unwrap_or_else(|| self.expr(rhs, src));
            let ty = if nullable_inner(self.structs, rt).is_some() { lt } else { inner };
            let r2 = self.coerce(rv, rt, ty);
            let rhs_end = self.fb.current_block();
            self.fb.br(join_b);
            self.fb.switch_to(lhs_b);
            let l2 = if ty == lt { lv } else { val };
            self.fb.br(join_b);
            self.switch(join_b);
            let r = self.fb.phi(vec![(lhs_b, l2), (rhs_end, r2)], ty);
            return (r, ty);
        }
        let lhs_b = self.fb.create_block("nc.lhs");
        let rhs_b = self.fb.create_block("nc.rhs");
        let join_b = self.fb.create_block("nc.join");
        let is_null = self.fb.cmp(CmpPred::Eq, lv.clone(), zero_of(lt));
        self.fb.cond_br(is_null, rhs_b, lhs_b);

        // The fallback arm runs only when `a` was null.
        self.switch(rhs_b);
        let (rv, rt) = self.expr(rhs, src);
        let rhs_end = self.fb.current_block();
        let ty = common_type(lt, rt);
        self.fb.switch_to(rhs_end);
        let r2 = self.coerce(rv, rt, ty);
        self.fb.br(join_b);

        // The `a`-is-non-null arm: just coerce the already-computed `a`.
        self.fb.switch_to(lhs_b);
        let l2 = self.coerce(lv, lt, ty);
        self.fb.br(join_b);

        self.switch(join_b);
        let r = self.fb.phi(vec![(lhs_b, l2), (rhs_end, r2)], ty);
        (r, ty)
    }

    /// N13: `(has_value, value)` of a `Nullable<T>` value of type `t`.
    fn nullable_parts(&mut self, v: Value, t: IrType) -> (Value, Value) {
        let IrType::Struct(id) = t else { unreachable!() };
        let inner = self.structs.defs[id.0 as usize].fields[0].ty;
        let slot = self.fb.alloca(t);
        self.fb.store(slot.clone(), v);
        let va = self.fb.field_addr(slot.clone(), id, 0);
        let val = self.fb.load(va, inner);
        let ha = self.fb.field_addr(slot, id, 1);
        let has = self.fb.load(ha, IrType::Bool);
        (has, val)
    }

    /// N13: a `Nullable<T>` value of type `t` from its parts.
    fn nullable_make(&mut self, t: IrType, val: Value, has: Value) -> Value {
        let IrType::Struct(id) = t else { unreachable!() };
        let slot = self.fb.alloca(t);
        self.fb.store(slot.clone(), zero_of(t));
        let va = self.fb.field_addr(slot.clone(), id, 0);
        self.fb.store(va, val);
        let ha = self.fb.field_addr(slot.clone(), id, 1);
        self.fb.store(ha, has);
        self.fb.load(slot, t)
    }

    /// N13: a binary operator with a `Nullable<T>` operand, lifted as
    /// upstream: `== null` tests the flag; `==` is true when both are empty
    /// or both hold equal values; an ordering is false when either is empty;
    /// `+ - * & | ^` give an empty result when either is empty.
    #[allow(clippy::too_many_arguments)]
    fn nullable_binary(
        &mut self,
        op: AstBin,
        (l, lt): (Value, IrType),
        (r, rt): (Value, IrType),
        lhs: &Expr,
        rhs: &Expr,
        src: &str,
    ) -> Option<(Value, IrType)> {
        let ln = nullable_inner(self.structs, lt);
        let rn = nullable_inner(self.structs, rt);
        let is_null = |e: &Expr| matches!(strip_parens(e), Expr::Null(_));
        if matches!(op, AstBin::Eq | AstBin::Ne) && (is_null(lhs) || is_null(rhs)) {
            let (v, t) = if is_null(rhs) { (l, lt) } else { (r, rt) };
            nullable_inner(self.structs, t)?;
            let (has, _) = self.nullable_parts(v, t);
            let want = Value::bool(matches!(op, AstBin::Ne));
            return Some((self.fb.cmp(CmpPred::Eq, has, want), IrType::Bool));
        }
        let (lh, lv, lvt) = match ln {
            Some(i) => {
                let (h, v) = self.nullable_parts(l, lt);
                (h, v, i)
            }
            None => (Value::bool(true), l, lt),
        };
        let (rh, rv, rvt) = match rn {
            Some(i) => {
                let (h, v) = self.nullable_parts(r, rt);
                (h, v, i)
            }
            None => (Value::bool(true), r, rt),
        };
        if !(lvt.is_int() || lvt.is_float() || lvt == IrType::Bool)
            || !(rvt.is_int() || rvt.is_float() || rvt == IrType::Bool)
        {
            return None;
        }
        let ct = if lvt == IrType::Bool && rvt == IrType::Bool { IrType::Bool } else { common_type(lvt, rvt) };
        let lv = self.coerce(lv, lvt, ct);
        let rv = self.coerce(rv, rvt, ct);
        let both = self.fb.bin(IrBin::And, lh.clone(), rh.clone(), IrType::Bool);
        match op {
            AstBin::Eq | AstBin::Ne => {
                // (lh == rh) && (!lh || lv == rv)
                let same = self.fb.cmp(CmpPred::Eq, lh.clone(), rh);
                let veq = self.fb.cmp(cmp_pred(AstBin::Eq, ct), lv, rv);
                let empty = self.fb.cmp(CmpPred::Eq, lh, Value::bool(false));
                let ok = self.fb.bin(IrBin::Or, empty, veq, IrType::Bool);
                let eq = self.fb.bin(IrBin::And, same, ok, IrType::Bool);
                let res = if matches!(op, AstBin::Ne) { self.fb.cmp(CmpPred::Eq, eq, Value::bool(false)) } else { eq };
                Some((res, IrType::Bool))
            }
            AstBin::Lt | AstBin::Le | AstBin::Gt | AstBin::Ge => {
                let c = self.fb.cmp(cmp_pred(op, ct), lv, rv);
                Some((self.fb.bin(IrBin::And, both, c, IrType::Bool), IrType::Bool))
            }
            AstBin::Add | AstBin::Sub | AstBin::Mul | AstBin::BitAnd | AstBin::BitOr | AstBin::BitXor => {
                let Some(id) = nullable_struct(self.structs, ct) else {
                    self.diag_at(
                        lhs.span(),
                        src,
                        &format!("`{}` of nullable values: no nullable of its result type ({ct:?}) is declared in the program", op.as_str()),
                    );
                    return Some((undef(lt), lt));
                };
                let v = self.arith(op, lv, rv, ct);
                let t = IrType::Struct(id);
                Some((self.nullable_make(t, v, both), t))
            }
            _ => None,
        }
    }

    /// N10: memberwise equality of two `Struct(sid)` values (an `i1`).
    fn struct_eq(&mut self, l: Value, r: Value, sid: StructId) -> Value {
        let ls = self.fb.alloca(IrType::Struct(sid));
        self.fb.store(ls.clone(), l);
        let rs = self.fb.alloca(IrType::Struct(sid));
        self.fb.store(rs.clone(), r);
        let fields: Vec<IrType> = self.structs.defs[sid.0 as usize]
            .fields
            .iter()
            .map(|f| f.ty)
            .collect();
        let mut acc = Value::bool(true);
        for (i, fty) in fields.into_iter().enumerate() {
            let la = self.fb.field_addr(ls.clone(), sid, i as u32);
            let ra = self.fb.field_addr(rs.clone(), sid, i as u32);
            let lv = self.fb.load(la, fty);
            let rv = self.fb.load(ra, fty);
            let e = match fty {
                IrType::Struct(inner) => self.struct_eq(lv, rv, inner),
                IrType::Float { .. } => self.fb.cmp(CmpPred::FOeq, lv, rv),
                _ => self.fb.cmp(CmpPred::Eq, lv, rv),
            };
            acc = self.fb.bin(IrBin::And, acc, e, IrType::Bool);
        }
        acc
    }

    fn binary(&mut self, op: AstBin, lhs: &Expr, rhs: &Expr, src: &str) -> (Value, IrType) {
        // N14: `a && b` / `a || b` short-circuit: `b` runs only when `a` does
        // not decide the result (it used to run both sides).
        if matches!(op, AstBin::And | AstBin::Or) {
            let (l, lt) = self.expr(lhs, src);
            let l = self.coerce_bool(l, lt);
            let slot = self.fb.alloca(IrType::Bool);
            self.fb.store(slot.clone(), l.clone());
            let rhs_b = self.fb.create_block(if op == AstBin::And { "and.rhs" } else { "or.rhs" });
            let join_b = self.fb.create_block("logic.join");
            if op == AstBin::And {
                self.fb.cond_br(l, rhs_b, join_b);
            } else {
                self.fb.cond_br(l, join_b, rhs_b);
            }
            self.fb.switch_to(rhs_b);
            let (r, rt) = self.expr(rhs, src);
            let r = self.coerce_bool(r, rt);
            self.fb.store(slot.clone(), r);
            self.fb.br(join_b);
            self.fb.switch_to(join_b);
            return (self.fb.load(slot, IrType::Bool), IrType::Bool);
        }
        // N8: a bare `.Case` operand resolves against the other operand's
        // int-backed enum (`e == .NotFound`), before the unique-name search.
        let is_dot = |e: &Expr| matches!(strip_parens(e), Expr::DotIdent { .. });
        let lhint = if is_dot(lhs) { self.enum_hint_for(rhs, lhs, src) } else { None };
        let rhint = if is_dot(rhs) { self.enum_hint_for(lhs, rhs, src) } else { None };
        // N11: a `(.)x` operand takes the other operand's type.
        let infer_cast = |e: &Expr| match strip_parens(e) {
            Expr::Cast { ty: AstType::Var(_), operand, .. } => Some(operand.clone()),
            _ => None,
        };
        let (l, mut lt, r, mut rt);
        match (infer_cast(lhs), infer_cast(rhs)) {
            (Some(lop), None) => {
                let (v, vt) = self.expr(&lop, src);
                (r, rt) = self.expr_enum_hinted(rhs, rhint.as_deref(), src);
                (l, lt) = (self.coerce(v, vt, rt), rt);
            }
            (None, Some(_)) => {
                (l, lt) = self.expr_enum_hinted(lhs, lhint.as_deref(), src);
                (r, rt) = self.lower_arg_targeted(lt, rhs, src).unwrap_or_else(|| self.expr(rhs, src));
            }
            _ => {
                (l, lt) = self.expr_enum_hinted(lhs, lhint.as_deref(), src);
                (r, rt) = self.expr_enum_hinted(rhs, rhint.as_deref(), src);
            }
        }
        // N7: an integer literal takes a 64-bit unsigned operand's type
        // (`x % 10` on a `uint64` is `urem`, not a signed `srem` of i64).
        let is_lit = |e: &Expr| matches!(strip_parens(e), Expr::Int(_));
        let u64t = IrType::Int { bits: 64, signed: false };
        if rt == u64t && lt == IrType::I64 && is_lit(lhs) {
            lt = u64t;
        } else if lt == u64t && rt == IrType::I64 && is_lit(rhs) {
            rt = u64t;
        }
        // N13: lifted operators on `Nullable<T>`.
        if (nullable_inner(self.structs, lt).is_some() || nullable_inner(self.structs, rt).is_some())
            && let Some(res) = self.nullable_binary(op, (l.clone(), lt), (r.clone(), rt), lhs, rhs, src)
        {
            return res;
        }
        // Operator overloading: when an operand is a user type (`struct`/`class`)
        // and it (or the other operand's type) defines a static `operator <sym>`
        // taking both operands, call it. Scalars skip this and take the kernel
        // paths below; a `Ref==Ref` with no `operator==` still falls to the
        // String-`Equals` / identity path.
        if (matches!(lt, IrType::Struct(_) | IrType::Ref(_))
            || matches!(rt, IrType::Struct(_) | IrType::Ref(_)))
            && let Some(sym) = operator_symbol(op)
            && let Some(res) = self.try_operator_overload(sym, l.clone(), lt, r.clone(), rt)
        {
            return res;
        }
        // N6: `e == null` / `e != null` on an event (a `Multicast` value) is
        // its emptiness: `e.mCount == 0` (an event has no null; this is the
        // C#-shaped surface newcomers write before raising it).
        if matches!(op, AstBin::Eq | AstBin::Ne)
            && let Some((mid, [_, count_ix, _])) = multicast_layout(self.structs)
        {
            let ev = if lt == IrType::Struct(mid) && matches!(rhs, Expr::Null(_)) {
                Some(l.clone())
            } else if rt == IrType::Struct(mid) && matches!(lhs, Expr::Null(_)) {
                Some(r.clone())
            } else {
                None
            };
            if let Some(ev) = ev {
                let slot = self.fb.alloca(IrType::Struct(mid));
                self.fb.store(slot.clone(), ev);
                let addr = self.fb.field_addr(slot, mid, count_ix);
                let n = self.fb.load(addr, IrType::I64);
                let pred = if matches!(op, AstBin::Ne) { CmpPred::Ne } else { CmpPred::Eq };
                let res = self.fb.cmp(pred, n, Value::Const(Const::Int(0, IrType::I64)));
                return (res, IrType::Bool);
            }
        }
        // FV-T3 (§5.4): `f == null` / `f != null` on a `$Func` value lowers to a
        // single compare of its `code` field (`f.code == null`), not a struct
        // compare. Either operand may be the `Func$` (the other being `null`,
        // i.e. a `Ptr` `Const::Null`).
        if matches!(op, AstBin::Eq | AstBin::Ne) {
            let fid = self.structs.func_struct;
            let func = IrType::Struct(fid);
            let code = if lt == func && rt.is_pointer() {
                Some(self.func_code_field(l.clone()))
            } else if rt == func && lt.is_pointer() {
                Some(self.func_code_field(r.clone()))
            } else {
                None
            };
            if let Some(code) = code {
                let pred = if matches!(op, AstBin::Ne) {
                    CmpPred::Ne
                } else {
                    CmpPred::Eq
                };
                let res = self.fb.cmp(pred, code, Value::Const(Const::Null));
                return (res, IrType::Bool);
            }
        }
        match op {
            AstBin::Add
            | AstBin::Sub
            | AstBin::Mul
            | AstBin::Div
            | AstBin::Mod
            | AstBin::BitAnd
            | AstBin::BitOr
            | AstBin::BitXor => {
                // Promote both operands to a common type so the IR op has
                // matching, well-typed operands (LLVM requires it).
                let ct = common_type(lt, rt);
                let l = self.coerce(l, lt, ct);
                let r = self.coerce(r, rt, ct);
                (self.arith(op, l, r, ct), ct)
            }
            // Shifts keep the shifted value's type; only the shift amount is
            // coerced to match it.
            AstBin::Shl | AstBin::Shr => {
                let st = if lt == IrType::Ptr { IrType::I64 } else { lt };
                let l = self.coerce(l, lt, st);
                let r = self.coerce(r, rt, st);
                (self.arith(op, l, r, st), st)
            }
            // `&&`/`||` lowered as bitwise on i1 for the kernel (no
            // short-circuit side effects yet); both sides become `i1`.
            AstBin::And => {
                let l = self.coerce_bool(l, lt);
                let r = self.coerce_bool(r, rt);
                (self.fb.bin(IrBin::And, l, r, IrType::Bool), IrType::Bool)
            }
            AstBin::Or => {
                let l = self.coerce_bool(l, lt);
                let r = self.coerce_bool(r, rt);
                (self.fb.bin(IrBin::Or, l, r, IrType::Bool), IrType::Bool)
            }
            // N9: `s == "lit"` / `"lit" != s` on a String compares the contents
            // (it used to compare the String's address with the literal's).
            AstBin::Eq | AstBin::Ne
                if (matches!(lt, IrType::Ref(_)) && matches!(strip_parens(rhs), Expr::Str(_)))
                    || (matches!(rt, IrType::Ref(_)) && matches!(strip_parens(lhs), Expr::Str(_))) =>
            {
                let ((sv, sty, lit), lv) =
                    if matches!(lt, IrType::Ref(_)) { ((l, lt, rhs), r) } else { ((r, rt, lhs), l) };
                let IrType::Ref(id) = sty else { unreachable!() };
                let Expr::Str(ls) = strip_parens(lit) else { unreachable!() };
                let n = decode_string_literal(ls.text(src)).len();
                let sym = self.structs.methods[id.0 as usize]
                    .get("EqualsChars")
                    .and_then(|c| c.first())
                    .map(|m| m.full_name.clone());
                let Some(sym) = sym else {
                    self.diag_at(*ls, src, "this type cannot be compared with a string literal");
                    return (undef(IrType::Bool), IrType::Bool);
                };
                let res = self.fb.call(sym, vec![sv, lv, Value::int(n as i128, IrType::I64)], IrType::Bool);
                let res = if matches!(op, AstBin::Ne) { self.fb.cmp(CmpPred::Eq, res, Value::bool(false)) } else { res };
                (res, IrType::Bool)
            }
            AstBin::Eq | AstBin::Ne
                if matches!(lt, IrType::Ref(_)) && matches!(rt, IrType::Ref(_)) =>
            {
                // Value equality for class references that define `Equals(Self)`
                // (e.g. String): `a == b` → `a.Equals(b)`, `a != b` → its
                // negation. Reference identity (and null comparison, where one
                // side isn't a `Ref`) falls through to the scalar compare below.
                let IrType::Ref(id) = lt else { unreachable!() };
                let eq = self.structs.methods[id.0 as usize]
                    .get("Equals")
                    .and_then(|c| pick_overload(c, &[rt], true))
                    .cloned();
                if let Some(eq) = eq {
                    let other = self.coerce(r, rt, eq.params[1]);
                    let res = self.fb.call(eq.full_name, vec![l, other], IrType::Bool);
                    let res = if matches!(op, AstBin::Ne) {
                        self.fb.cmp(CmpPred::Eq, res, Value::bool(false))
                    } else {
                        res
                    };
                    (res, IrType::Bool)
                } else {
                    let ct = common_type(lt, rt);
                    let l = self.coerce(l, lt, ct);
                    let r = self.coerce(r, rt, ct);
                    (self.fb.cmp(cmp_pred(op, ct), l, r), IrType::Bool)
                }
            }
            // N10: two values of one struct type with no operator. `==`/`!=`
            // compare memberwise (upstream's default for a generic `T == T`
            // over a struct); an ordering has no meaning, so it traps if ever
            // reached (it is only lowered in monomorphs like `List<Pt>.Sort`
            // that a program need not call). Never the backend's `undef`.
            AstBin::Lt | AstBin::Le | AstBin::Gt | AstBin::Ge | AstBin::Eq | AstBin::Ne
                if matches!(lt, IrType::Struct(_)) && lt == rt =>
            {
                let IrType::Struct(sid) = lt else { unreachable!() };
                if matches!(op, AstBin::Eq | AstBin::Ne) {
                    let eq = self.struct_eq(l, r, sid);
                    let res = if matches!(op, AstBin::Ne) {
                        self.fb.cmp(CmpPred::Eq, eq, Value::bool(false))
                    } else {
                        eq
                    };
                    (res, IrType::Bool)
                } else {
                    self.fb.trap(false);
                    (Value::bool(false), IrType::Bool)
                }
            }
            AstBin::Lt | AstBin::Le | AstBin::Gt | AstBin::Ge | AstBin::Eq | AstBin::Ne => {
                let ct = common_type(lt, rt);
                let l = self.coerce(l, lt, ct);
                let r = self.coerce(r, rt, ct);
                (self.fb.cmp(cmp_pred(op, ct), l, r), IrType::Bool)
            }
            // N9: `a <=> b` on scalars is `int`: -1, 0 or 1.
            AstBin::Compare
                if (lt.is_int() || lt.is_float()) && (rt.is_int() || rt.is_float()) =>
            {
                let ct = common_type(lt, rt);
                let l = self.coerce(l, lt, ct);
                let r = self.coerce(r, rt, ct);
                let gt = self.fb.cmp(cmp_pred(AstBin::Gt, ct), l.clone(), r.clone());
                let ls = self.fb.cmp(cmp_pred(AstBin::Lt, ct), l, r);
                let gt = self.coerce(gt, IrType::Bool, IrType::I64);
                let ls = self.coerce(ls, IrType::Bool, IrType::I64);
                (self.fb.bin(IrBin::Sub, gt, ls, IrType::I64), IrType::I64)
            }
            // N9: anything else is a diagnostic (it used to lower to `undef`).
            _ => {
                self.diag_at(
                    lhs.span(),
                    src,
                    &format!("operator `{}` is not supported on these operands", op.as_str()),
                );
                (undef(lt), lt)
            }
        }
    }

    /// Emit a value-producing arithmetic/bitwise op of result type `ty`.
    fn arith(&mut self, op: AstBin, l: Value, r: Value, ty: IrType) -> Value {
        let f = ty.is_float();
        let s = ty.is_signed();
        let irop = match op {
            AstBin::Add => with_float(f, IrBin::Add, IrBin::FAdd),
            AstBin::Sub => with_float(f, IrBin::Sub, IrBin::FSub),
            AstBin::Mul => with_float(f, IrBin::Mul, IrBin::FMul),
            AstBin::Div => {
                if f {
                    IrBin::FDiv
                } else if s {
                    IrBin::SDiv
                } else {
                    IrBin::UDiv
                }
            }
            AstBin::Mod => {
                if f {
                    IrBin::FRem
                } else if s {
                    IrBin::SRem
                } else {
                    IrBin::URem
                }
            }
            AstBin::BitAnd => IrBin::And,
            AstBin::BitOr => IrBin::Or,
            AstBin::BitXor => IrBin::Xor,
            AstBin::Shl => IrBin::Shl,
            AstBin::Shr => {
                if s {
                    IrBin::AShr
                } else {
                    IrBin::LShr
                }
            }
            _ => IrBin::Add, // unreachable for callers
        };
        self.fb.bin(irop, l, r, ty)
    }

    /// Resolve an lvalue expression to `(pointer, pointee-type)`: a local's
    /// stack slot, or a struct field address via `fieldaddr`. `None` for
    /// anything not (yet) a storable place — callers degrade.
    fn lvalue(&mut self, e: &Expr, src: &str) -> Option<(Value, IrType)> {
        // N13: `(&x).f` is `x.f` (a member through the address of a place).
        if let Expr::Member { span, base, name, conditional: false } = e
            && let Expr::Unary { op: UnOp::AddrOf, operand, .. } = strip_parens(base)
        {
            let rewritten = Expr::Member { span: *span, base: operand.clone(), name: *name, conditional: false };
            return self.lvalue(&rewritten, src);
        }
        // N8: `mItems[i]` on a bare instance field means `this.mItems[i]` —
        // the index paths read the element type off the field (a bare name
        // has none, and the read used to lower to `undef`).
        if let Expr::Index { span, base, args } = e
            && let Expr::Ident(s) = &**base
            && self.lookup(s.text(src)).is_none()
            && matches!(self.bare_member(s.text(src)), Some(BareName::Field))
        {
            let rewritten = Expr::Index {
                span: *span,
                base: Box::new(implicit_this_member(*s)),
                args: args.clone(),
            };
            return self.lvalue(&rewritten, src);
        }
        match e {
            Expr::Paren { inner, .. } => self.lvalue(inner, src),
            Expr::Ident(s) => self.lookup(s.text(src)).or_else(|| {
                // N4: a bare field / static name of the enclosing type (or a base).
                match self.bare_member(s.text(src))? {
                    BareName::Field => self.lvalue(&implicit_this_member(*s), src),
                    // A property is not a place; `assign` rewrites it to
                    // `this.name = v` (the setter path) before asking.
                    BareName::Property => None,
                    BareName::Static(sym, ty) => Some((self.fb.global_addr(sym), ty)),
                }
            }),
            Expr::This(_) => self.this_slot.clone(),
            // N10: `*p = v` stores through a typed pointer.
            Expr::Unary { op: UnOp::Deref, operand, .. } => {
                let elem = self.ptr_elem_of(operand, src)?;
                let (v, _) = self.expr(operand, src);
                Some((v, elem))
            }
            Expr::Member { base, name, .. } => {
                // A `static` field is a mutable global addressed as `Type.Field`.
                // Resolving it here — before the instance-field path — makes
                // reads, plain assignment, and compound assignment all work,
                // since `lvalue` powers all three. Falls through to the
                // instance path when the symbol isn't a registered static.
                if let Expr::Ident(s) = &**base {
                    let sym = format!("{}.{}", s.text(src), name.text(src));
                    if let Some(&ty) = self.structs.statics.get(&sym) {
                        return Some((self.fb.global_addr(sym), ty));
                    }
                }
                // N6: `Outer.Inner.sX` (a nested type's static through its
                // dotted path) and `Box<int32>.sX` / `Box<T>.sX` (a monomorph's
                // static, named through the instantiation).
                let static_sym = if let Some(id) = self.generic_type_base(base, src) {
                    Some(format!("{}{}", self.structs.prefixes[id.0 as usize], name.text(src)))
                } else {
                    dotted_path(base, src).map(|p| format!("{p}.{}", name.text(src)))
                };
                if let Some(sym) = static_sym
                    && self.lookup(sym.split('.').next().unwrap_or("")).is_none()
                {
                    if let Some(&ty) = self.structs.statics.get(&sym) {
                        return Some((self.fb.global_addr(sym), ty));
                    }
                    // N7: `Inner.sX` from inside `A` (or a sibling nested
                    // type): the path is relative to an enclosing type.
                    if let Some(id) = self.cur_type {
                        let mut prefix = self.structs.prefixes[id.0 as usize].clone();
                        loop {
                            let cand = format!("{prefix}{sym}");
                            if let Some(&ty) = self.structs.statics.get(&cand) {
                                return Some((self.fb.global_addr(cand), ty));
                            }
                            match prefix.trim_end_matches('.').rfind('.') {
                                Some(cut) => prefix.truncate(cut + 1),
                                None => break,
                            }
                        }
                    }
                }
                // N10: a `T*` to a struct auto-dereferences (`p.mA = 5`).
                let (body_ptr, id) = match self.struct_base(base, src) {
                    Some(r) => r,
                    None => match self.ptr_elem_of(base, src)? {
                        IrType::Struct(id) => (self.expr(base, src).0, id),
                        _ => return None,
                    },
                };
                let fname = name.text(src);
                // Copy index + field type out, ending the `defs` borrow before
                // the `&mut self` field-address emit.
                let (idx, fty) = {
                    let def = &self.structs.defs[id.0 as usize];
                    let i = def.fields.iter().position(|f| f.name == fname)?;
                    (i as u32, def.fields[i].ty)
                };
                Some((self.fb.field_addr(body_ptr, id, idx), fty))
            }
            // `p[i]` over a typed pointer: address = base + index·sizeof(elem).
            Expr::Index { base, args, .. }
                if args.len() == 1
                    && self
                        .expr_struct_id(base, src)
                        .is_some_and(|id| self.structs.sized_info.contains_key(&id)) =>
            {
                // N11: `a[i]` on a fixed-size array: the element in place.
                let id = self.expr_struct_id(base, src)?;
                let (elem, _) = self.structs.sized_info[&id];
                let addr = match self.lvalue(base, src) {
                    Some((a, _)) => a,
                    None => {
                        let (v, t) = self.expr(base, src);
                        let slot = self.fb.alloca(t);
                        self.fb.store(slot.clone(), v);
                        slot
                    }
                };
                let (iv, it) = self.index_value(&args[0], src);
                let iv = self.coerce(iv, it, IrType::I64);
                Some((self.fb.elem_addr(addr, elem, iv), elem))
            }
            // N12: `Make()[i]` — a bare call returning a fixed-size array:
            // spill the returned value and index it.
            Expr::Index { base, args, .. }
                if args.len() == 1
                    && let Expr::Call { callee, .. } = strip_parens(base)
                    && let Expr::Ident(n) = strip_parens(callee)
                    && let Some(cands) = self.methods.get(n.text(src))
                    && let Some(IrType::Struct(id)) = cands.first().map(|c| c.ret)
                    && self.structs.sized_info.contains_key(&id)
                    && cands.iter().all(|c| c.ret == IrType::Struct(id)) =>
            {
                let (elem, _) = self.structs.sized_info[&id];
                let (v, t) = self.expr(base, src);
                let slot = self.fb.alloca(t);
                self.fb.store(slot.clone(), v);
                let (iv, it) = self.index_value(&args[0], src);
                let iv = self.coerce(iv, it, IrType::I64);
                Some((self.fb.elem_addr(slot, elem, iv), elem))
            }
            Expr::Index { base, args, .. } => {
                let elem = self.ptr_elem_of(base, src)?;
                let idx_expr = args.first()?;
                let (basev, _bt) = self.expr(base, src);
                let (iv, it) = self.index_value(idx_expr, src);
                let mut iv = self.coerce(iv, it, IrType::I64);
                // N12: `a[i, j, …]` on a multi-dimensional array: row-major,
                // each later index scaled by the stored dimension lengths.
                for (d, ix) in args.iter().enumerate().skip(1) {
                    let da = self.md_dim_addr(basev.clone(), elem, Value::int(d as i128, IrType::I64));
                    let dl = self.fb.load(da, IrType::I64);
                    let (jv, jt) = self.index_value(ix, src);
                    let jv = self.coerce(jv, jt, IrType::I64);
                    let m = self.fb.bin(IrBin::Mul, iv, dl, IrType::I64);
                    iv = self.fb.bin(IrBin::Add, m, jv, IrType::I64);
                }
                Some((self.fb.elem_addr(basev, elem, iv), elem))
            }
            _ => None,
        }
    }

    /// Lower a switch case-label value. A bare `.Case` (`DotIdent`) is resolved
    /// against the scrutinee's int-backed enum `scrut_enum` (which the plain
    /// expression path can't, since the enum name is only known from the
    /// scrutinee); everything else lowers as an ordinary expression.
    fn lower_case_value(
        &mut self,
        pat: &Expr,
        scrut_enum: Option<&str>,
        src: &str,
    ) -> (Value, IrType) {
        if let Expr::DotIdent { name, .. } = pat
            && let Some(en) = scrut_enum
            && let Some(cases) = self.structs.enums.get(en)
            && let Some(&v) = cases.get(name.text(src))
        {
            let i32t = IrType::Int {
                bits: 32,
                signed: true,
            };
            return (Value::int(v as i128, i32t), i32t);
        }
        self.expr(pat, src)
    }

    /// `Enum.Case` where `Enum` is a registered enum and `Case` is one of its
    /// members → the constant int32 value.
    fn try_enum_const(&self, base: &Expr, name: &str, src: &str) -> Option<(Value, IrType)> {
        if let Expr::Ident(s) = base
            && let Some(cases) = self.structs.enums.get(s.text(src))
            && let Some(&v) = cases.get(name)
        {
            return Some((
                Value::int(
                    v as i128,
                    IrType::Int {
                        bits: 32,
                        signed: true,
                    },
                ),
                IrType::Int {
                    bits: 32,
                    signed: true,
                },
            ));
        }
        None
    }

    /// `Enum.Case(args)` (or payloadless `Enum.Case`) for a *payload* enum →
    /// construct its tagged-union struct: store the case discriminant in `$disc`
    /// and each argument in `$p{i}` (coerced to that case's declared payload
    /// type), then load the struct value. `None` if it isn't a payload-enum case.
    /// The unique payload enum with a case named `case` → `(struct id,
    /// discriminant, payload field types)`. `None` if no payload enum — or more
    /// than one — has that case, so a target-typed `.Case(args)` is constructed
    /// only when unambiguous. (A qualified `Enum.Case` always resolves by name.)
    fn payload_enum_for_case(&self, case: &str) -> Option<(StructId, i64, Vec<IrType>)> {
        let mut found = None;
        for (id, cases) in &self.structs.enum_cases {
            if let Some((_, disc, ptys)) = cases.iter().find(|(n, _, _)| n == case) {
                if found.is_some() {
                    return None; // ambiguous across enums
                }
                found = Some((*id, *disc, ptys.clone()));
            }
        }
        found
    }

    /// Build a payload-enum value: alloca its struct, store the discriminant in
    /// `$disc` and each argument in `$p{i}` (coerced to that case's payload type),
    /// then load the aggregate.
    fn build_enum_value(
        &mut self,
        id: StructId,
        disc: i64,
        ptys: &[IrType],
        args: &[Expr],
        src: &str,
    ) -> (Value, IrType) {
        let sty = IrType::Struct(id);
        let slot = self.fb.alloca(sty);
        let disc_addr = self.fb.field_addr(slot.clone(), id, 0);
        self.fb.store(
            disc_addr,
            Value::int(
                disc as i128,
                IrType::Int {
                    bits: 32,
                    signed: true,
                },
            ),
        );
        let hint_cands = std::mem::take(&mut self.payload_hint_cands);
        for (i, a) in args.iter().enumerate() {
            let want = ptys.get(i).copied();
            // TA-8 (§3.8 #6): back-fill a PENDING payload arg against the case's
            // declared payload type, so `Enum.Case(.(1,2))` / `.Case(.(1,2))` with
            // a value-struct payload constructs the inner `.(…)` against `ptys[i]`
            // instead of lowering it to `undef` via the plain `self.expr` path. A
            // concrete payload arg, or a pending one with no declared payload slot,
            // takes the eager `self.expr` path verbatim — byte-identical to pre-TA-8.
            let (v, t) = match want {
                Some(pty) if arg_is_pending(a, src) => match self.lower_arg_targeted(pty, a, src) {
                    Some(r) => r,
                    // N9: a bare `.Case` of an int-backed enum (erased to `int32`
                    // in the payload slot) resolves by unique case name, or is
                    // an "ambiguous" diagnostic — it used to store `undef`.
                    None if matches!(strip_parens(a), Expr::DotIdent { .. }) => {
                        // N13: the payload's declared enum first (`.EnumN(.A)`).
                        let declared = self
                            .structs
                            .case_payload_tys
                            .get(&(id, disc))
                            .and_then(|v| v.get(i))
                            .filter(|n| self.structs.enums.contains_key(n.as_str()) && !self.structs.payload_enums.contains_key(n.as_str()))
                            .cloned();
                        let hint = declared.or_else(|| self.unique_enum_with_case(&hint_cands, a, src));
                        self.expr_enum_hinted(a, hint.as_deref(), src)
                    }
                    None => {
                        self.diag_at(a.span(), src, "this enum payload argument cannot be typed against the case's payload type");
                        (undef(pty), pty)
                    }
                },
                _ => self.expr(a, src),
            };
            let want = want.unwrap_or(t);
            let cv = self.coerce(v, t, want);
            let fa = self.fb.field_addr(slot.clone(), id, (1 + i) as u32);
            self.fb.store(fa, cv);
        }
        let val = self.fb.load(slot, sty);
        (val, sty)
    }

    /// Qualified `Enum.Case(args)` (base is the enum's name) → construct it.
    /// `None` if `base.case` isn't a payload-enum case.
    fn try_enum_construct(
        &mut self,
        base: &Expr,
        case: &str,
        args: &[Expr],
        src: &str,
    ) -> Option<(Value, IrType)> {
        // `Enum.Case` (base = the enum's name) or `Enum<T>.Case` (base = a generic
        // application) → the key into `payload_enums` is the (possibly mangled) name.
        let key = match base {
            Expr::Ident(s) => s.text(src).to_string(),
            Expr::Generic {
                base: gbase, args, ..
            } => {
                let Expr::Ident(s) = &**gbase else {
                    return None;
                };
                let argtys: Vec<IrType> = args
                    .iter()
                    .map(|a| lower_ty_env(a, src, self.structs, self.env))
                    .collect();
                mangle_generic(s.text(src), &argtys)
            }
            _ => return None,
        };
        let id = *self.structs.payload_enums.get(&key)?;
        let (disc, ptys) = {
            let cases = self.structs.enum_cases.get(&id)?;
            let (_, disc, ptys) = cases.iter().find(|(n, _, _)| n == case)?;
            (*disc, ptys.clone())
        };
        Some(self.build_enum_value(id, disc, &ptys, args, src))
    }

    /// Resolve `l <sym> r` to a user-defined `operator <sym>`: scan both operand
    /// types for a static two-argument operator method whose name matches (with
    /// whitespace ignored — `operator +` and `operator+` are the same), coerce
    /// each operand to the method's declared parameter type, and emit the call.
    /// `None` if neither type defines it (the caller then tries the kernel paths).
    fn try_operator_overload(
        &mut self,
        sym: &str,
        l: Value,
        lt: IrType,
        r: Value,
        rt: IrType,
    ) -> Option<(Value, IrType)> {
        let want = format!("operator{sym}");
        let mut found: Option<MethodSig> = None;
        for ty in [lt, rt] {
            let id = match ty {
                IrType::Struct(id) | IrType::Ref(id) => id,
                _ => continue,
            };
            // Among this type's `operator<sym>` overloads, pick the one whose two
            // parameters best fit the operand types — so `String + String` and
            // `String + char8` resolve to their respective overloads instead of
            // whichever was registered first (which would coerce a `char8` into a
            // `String` reference and dereference garbage).
            let mut best: Option<(MethodSig, u32)> = None;
            for (key, sigs) in &self.structs.methods[id.0 as usize] {
                if key.split_whitespace().collect::<String>() != want {
                    continue;
                }
                for s in sigs.iter().filter(|s| !s.is_instance && s.params.len() == 2) {
                    let score = type_affinity(s.params[0], lt) + type_affinity(s.params[1], rt);
                    if best.as_ref().is_none_or(|(_, bs)| score > *bs) {
                        best = Some((s.clone(), score));
                    }
                }
            }
            if let Some((sig, _)) = best {
                found = Some(sig);
                break;
            }
        }
        let sig = found?;
        let a = self.coerce(l, lt, sig.params[0]);
        let b = self.coerce(r, rt, sig.params[1]);
        Some((
            self.fb.call(sig.full_name.clone(), vec![a, b], sig.ret),
            sig.ret,
        ))
    }

    /// Resolve `<sym> v` to a user-defined one-arg `operator <sym>` on `v`'s type.
    /// Mirrors [`Self::try_operator_overload`] but for a single operand (so it
    /// picks the unary `operator-` over the binary one by param count).
    fn try_unary_operator_overload(
        &mut self,
        sym: &str,
        v: Value,
        t: IrType,
    ) -> Option<(Value, IrType)> {
        let id = match t {
            IrType::Struct(id) | IrType::Ref(id) => id,
            _ => return None,
        };
        let want = format!("operator{sym}");
        let mut found: Option<MethodSig> = None;
        for (key, sigs) in &self.structs.methods[id.0 as usize] {
            if key.split_whitespace().collect::<String>() != want {
                continue;
            }
            if let Some(sig) = sigs.iter().find(|s| !s.is_instance && s.params.len() == 1) {
                found = Some(sig.clone());
                break;
            }
        }
        let sig = found?;
        let a = self.coerce(v, t, sig.params[0]);
        Some((
            self.fb.call(sig.full_name.clone(), vec![a], sig.ret),
            sig.ret,
        ))
    }

    /// Lower `e` *target-typed against `target`* — the single canonical path for
    /// every target-typed dot-form construction site (local-init, assignment RHS,
    /// `return`, and — from TA-2 on — call arguments). Tries the four
    /// `try_target_typed_*` constructors in the canonical order
    /// **enum → tuple → ctor → initializer** and returns the first that fires;
    /// `None` if `e` is not a recognized dot-form for `target` (the caller then
    /// falls back to a plain `self.expr(e, src)`).
    ///
    /// The order is immaterial for correctness (§3.5): the four guards are
    /// pairwise disjoint on the `Expr` shape — `try_target_typed_enum` fires only
    /// on `DotIdent` / `Call(DotIdent)`, `try_target_typed_tuple` only on
    /// `Expr::Tuple`, `try_target_typed_ctor` only on `Call(DotIdent ".")`, and
    /// `try_target_typed_initializer` only on `Expr::Initializer` — so no single
    /// expression can match two of them. (The enum and ctor guards both look at
    /// `Call(DotIdent)`, but enum requires `target` be a payload-enum struct while
    /// ctor requires the callee name be exactly `"."`; for a `.(args)` against a
    /// non-enum struct only ctor fires, and for a `.Case(args)` only enum fires.)
    /// This is the single source of truth for the try-order; the three existing
    /// sites now delegate here (§9 Task 1).
    fn lower_arg_targeted(
        &mut self,
        target: IrType,
        e: &Expr,
        src: &str,
    ) -> Option<(Value, IrType)> {
        if let Some(inner) = self.alloc_method_ref(e, src) {
            return self.lower_arg_targeted(target, inner, src).or_else(|| Some(self.expr(inner, src)));
        }
        // MX-T3: a value-yielding mixin call in a TARGET-typed position
        // (`int32 a = Double!(15)`, `return .Ok(Try!(…))`, a typed call arg) —
        // splice with `target` so the result slot is sized/target-typed correctly
        // (mixins.md §3.5). `expand_mixin` returns `None` for a declined shape, so
        // we fall through to the other dot-form guards (a `MixinCall` is none of
        // them — they return `None` too — and the bare `expr` path then takes the
        // synthetic-`Call` fallback).
        if let Expr::MixinCall {
            callee,
            type_args,
            args,
            ..
        } = e
            && let Some(r) = self.expand_mixin(callee, type_args, args, Some(target), false, src)
        {
            return Some(r);
        }
        // MX-T4.5: `default` / `default(T)` in a target-typed position (a
        // `return default` in a `Result<T,E>.Unwrap()` `.Err` arm, a typed local
        // init, a typed arg) yields the zeroed target type — the design's
        // `.Err → default` (zeroed `T`). Without this it falls through to
        // `Expr::Ident("default")` → `undef(I64)` (garbage when coerced).
        if is_default_expr(e, src) {
            return Some((zero_of(target), target));
        }
        // N11: `.(a, b, …)` for a fixed-size array `T[N]`: the elements in
        // order (each target-typed to `T`), the rest zero.
        if let IrType::Struct(id) = target
            && self.structs.sized_info.contains_key(&id)
            && let Expr::Call { callee, args, .. } = strip_parens(e)
            && matches!(&**callee, Expr::DotIdent { name, .. } if name.text(src) == ".")
        {
            return Some(self.lower_sized_init(target, args, e, src));
        }
        // N11: `new .(…)` / `scope .(…)` / `new .() { … }` construct the target
        // class.
        if let IrType::Ref(id) = target
            && matches!(self.structs.kinds[id.0 as usize], StructKind::Ref)
            && let Expr::Prefix { kw: PrefixKw::New | PrefixKw::Scope, operand, .. } = strip_parens(e)
            && is_dot_new_operand(operand, src)
        {
            self.new_target = Some(id);
            let r = self.expr(e, src);
            self.new_target = None;
            return Some(r);
        }
        // N10: `(.)x` casts to the target type.
        if let Expr::Cast { ty: AstType::Var(_), operand, .. } = strip_parens(e) {
            let (v, vt) = self
                .lower_arg_targeted(target, operand, src)
                .unwrap_or_else(|| self.expr(operand, src));
            return Some((self.coerce(v, vt, target), target));
        }
        self.try_target_typed_enum(target, e, src)
            .or_else(|| self.try_target_typed_tuple(target, e, src))
            .or_else(|| self.try_target_typed_ctor(target, e, src))
            .or_else(|| self.try_target_typed_initializer(target, e, src))
    }

    /// MX-T3 — the mixin splice (mixins.md §3.3/§3.4/§3.5/§3.6). Expand a
    /// `Name!(args)` call by SPLICING the resolved mixin's body into the CURRENT
    /// lowering (reusing `self`, the live `Lowerer`), so `return`/`break`/
    /// `continue` in the body escape to the CALLER for free and every spliced SSA
    /// value dominates naturally. Returns:
    ///   - `Some((value, ty))` when the call was expanded — for a value-yielding
    ///     mixin `value` is the loaded result slot; for a statement-context call
    ///     (no yield needed) `(undef(Void), Void)` (the caller discards it).
    ///   - `None` when the strict gate (§3.8) DECLINES — the caller then falls
    ///     through to the EXISTING verifiable path (the synthetic-`Call`), so
    ///     every shape `Mixins.bf` uses lowers exactly as before (R7).
    ///
    /// `target` is the call-site target type (a `Local`/`Return`/typed-arg slot)
    /// when known — it sizes the result slot for a value-yielding mixin (§3.5). In
    /// the v1 first slice an untargeted value mixin (`None` target) infers the
    /// slot type from the trailing-yield expression's lowered type (single-pass:
    /// we lower the yield once into the slot and take its own type as the slot
    /// type), which covers the corpus shapes; a genuinely-ambiguous untargeted
    /// position simply yields whatever the trailing expr lowers to.
    fn expand_mixin(
        &mut self,
        callee: &Expr,
        type_args: &[AstType],
        args: &[Expr],
        target: Option<IrType>,
        cascade: bool,
        src: &str,
    ) -> Option<(Value, IrType)> {
        // 1. Resolve the mixin's simple name from the callee. v1 resolves a bare
        //    `Name!(…)` or a qualified `Recv.Name!(…)` by the trailing segment
        //    (mixins are a separate namespace, §10). A non-name callee (an
        //    expression result) is not a mixin reference → decline.
        let name = match callee {
            Expr::Ident(s) => s.text(src),
            Expr::Member { name, .. } => name.text(src),
            _ => return None,
        };
        let overloads = self.structs.mixins.get(name)?;
        // Pick the overload whose arity matches the call (v1 resolves by arity).
        let def = overloads
            .iter()
            .find(|d| d.params.len() == args.len())
            .cloned()?;

        // 2. The caller's file index in `srcs` (v1 same-file gate). The Lowerer
        //    is handed the borrowed `src` of the file it is lowering; find the
        //    matching owned copy in `structs.srcs` by content (the prelude +
        //    user files are few; this runs only at a mixin call site). A miss
        //    (shouldn't happen) declines.
        let caller_src_file = self.structs.srcs.iter().position(|s| s == src)?;

        // 3. Build the call-site facts and run the strict gate. `has_this` is
        //    whether the live caller has a `this` slot (an instance context).
        let site = MixinCallSite {
            has_type_args: !type_args.is_empty(),
            arg_count: args.len(),
            has_this: self.this_slot.is_some(),
            caller_src_file,
            // The const/comptime context is NOT reachable through `expr` lowering
            // (a const-field initializer never lowers a `MixinCall` — §3.8 belt-
            // and-braces note), so it is `false` here.
            in_const_or_comptime: false,
            cascade,
        };
        // The body's declaring source (mixins.md §3.2: `srcs[def.src_file]`). In
        // v1 (same-file gate) this equals `src`; threaded faithfully so MX-T7 can
        // relax the gate. Copy the `&'a StructTable` reference out first so the
        // borrowed source has the Lowerer's `'a` lifetime (NOT a borrow of `self`)
        // — it must stay valid across the `&mut self` body-lowering calls below.
        let structs: &'a StructTable = self.structs;
        let body_src: &'a str = structs.srcs[def.src_file].as_str();
        match mixin_expandable(&def, &site, body_src) {
            Ok(()) => {}
            // WIDEN the gate (mixins.md §3.4, MX-T2.5's deferred relaxation): a
            // body free name that RESOLVES to a caller local/param in the live
            // Lowerer scope is the SUPPORTED caller-binding case — the splice
            // reuses the live scope where those names ARE bound (e.g.
            // `mixin_stmt_basic` mutating a caller local). Only re-admit when
            // EVERY free name resolves via `self.lookup`; an owner field/static
            // bare name (`MixA`'s `mA`, `MixC`'s `sA`) does NOT (`Expr::Ident`
            // resolves only locals/params, never an implicit `this.field`), so
            // those stay declined and `Mixins.bf` stays verify-clean (R7).
            Err(MixinDecline::FreeNameInBody) => {
                if !self.all_free_names_resolve(&def, body_src) {
                    return None;
                }
            }
            // Every OTHER decline (generic, lambda/local-fn, place-yield,
            // unsupported param kind, var-write-back, static-`this`, cascade,
            // const-context, cross-file, depth) keeps the existing path.
            Err(_) => return None,
        }

        // 4. Depth guard (§3.3 step 3 / §3.6): the new splice's depth is the
        //    current stack length + 1. On overflow, decline (graceful skip — a
        //    recursive mixin chain falls back to the existing path).
        let depth = self.mixin_stack.len() + 1;
        if depth > MIXIN_MAX_DEPTH {
            return None;
        }

        // 4b. MX-T4 EMPTY-LOOP GUARD (mixins.md §3.6): a `break`/`continue` in the
        //     body targets the CALLER's innermost loop (`self.loops.last()`). If the
        //     body would escape to a caller loop (`body_escapes_caller_loop`) but
        //     the caller has NO enclosing loop here (`self.loops` is empty — this is
        //     the `caller_loops_len` the `MixinFrame` snapshots), the existing
        //     `Stmt::Break`/`Continue` arms would silently no-op WITHOUT setting
        //     `terminated`, letting the splice keep lowering past the intended
        //     terminator. v1 declines this degenerate shape up front (graceful skip
        //     → existing verifiable path) so no novel/wrong IR is emitted and no
        //     panic occurs. `caller_loops_len == 0` is read here as `self.loops`
        //     length (the value snapshotted into the frame below).
        if self.loops.is_empty() && body_escapes_caller_loop(&def.body) {
            return None;
        }

        // The result slot type for a value-yielding mixin: the call-site target
        // when known (§3.5 common case). When untargeted, we discover it from the
        // trailing yield's lowered type below (so we alloca *after* learning it).
        // A statement-context call passes `target == None` AND has no yield-store
        // because its trailing value is discarded — distinguished by the body
        // form at splice time (§3.5).

        // 5. Snapshot the lockstep stack depths BEFORE pushing anything (§3.3
        //    step 4) — the unconditional truncation (step 8 / R5) restores these
        //    even on an escaping body. `loops_snap` (== `caller_loops_len`, also
        //    recorded in the `MixinFrame` below) lets MX-T4 restore `self.loops`
        //    if a body somehow opened a loop it didn't close (R5: a body splice
        //    must leave `self.loops` exactly as it found it; a defensive truncate
        //    keeps a later caller mixin call from desyncing).
        let scopes_snap = self.scopes.len();
        let defers_snap = self.defers.len();
        let scope_allocs_snap = self.scope_allocs.len();
        let mixin_snap = self.mixin_stack.len();
        let loops_snap = self.loops.len();

        // 6. Push the lockstep frame (mirrors `Stmt::Block`, 6200-6202) so params
        //    + body-locals live in a fresh scope and don't leak into the caller.
        self.scopes.push(HashMap::new());
        self.defers.push(Vec::new());
        self.scope_allocs
            .push((self.fb.current_block(), Vec::new()));
        self.mixin_stack.push(MixinFrame {
            // The caller's `ret_ty` at the splice point. A `return expr` in the
            // body lowers through `Stmt::Return` which coerces to `self.ret_ty`
            // (the live caller's, never mutated during a splice) — so this
            // snapshot EQUALS the type the escape actually coerces to. MX-T4
            // reads it back below to assert the escape targeted the caller.
            caller_ret_ty: self.ret_ty,
            // The caller's loop depth — a `break`/`continue` in the body targets
            // `self.loops.last()` (the caller's innermost). Snapshotted for the
            // empty-loop guard (checked above) and the post-splice restore.
            caller_loops_len: loops_snap,
            depth,
        });

        // 7. PARAM-BIND-ONCE (§3.3 step 6): evaluate each arg EXACTLY ONCE in the
        //    caller's context, store into a fresh alloca, and bind the param name
        //    as an ordinary local in the splice scope. The body referencing the
        //    param then loads the bound slot — args are never re-evaluated per use
        //    (proven by `mixin_arg_once`). `VarInfer` infers the slot type from
        //    the arg's lowered type (no declared-type coercion).
        for (p, a) in def.params.iter().zip(args.iter()) {
            // A declared (non-`var`) param type target-types the arg (so a typed
            // slot picks the right monomorph / coercion); a `var` param infers.
            let declared = match p.kind {
                MixinParamKind::VarInfer => None,
                _ => p
                    .ty
                    .as_ref()
                    .map(|t| lower_value_ty(t, src, self.structs, self.env)),
            };
            let (v, t) = declared
                .and_then(|target| self.lower_arg_targeted(target, a, src))
                .unwrap_or_else(|| self.expr(a, src));
            let slot_ty = declared.unwrap_or(t);
            let slot = self.fb.alloca(slot_ty);
            let cv = self.coerce(v, t, slot_ty);
            self.fb.store(slot.clone(), cv);
            self.bind(&p.name, slot, slot_ty, None);
        }

        // 8. SPLICE the body, capturing the yield for a value-yielding call.
        //    The body form drives statement-vs-expression (§3.5):
        //      - `MethodBody::Expr(e)`  → the operand `e` is the yield.
        //      - `MethodBody::Block`    → lower the leading statements normally;
        //        the trailing bare `Stmt::Expr` is the yield (block-trailing-yield).
        //    `want_value` is whether the call is in expression position (a value
        //    is needed). In statement position the trailing value is discarded.
        let want_value = !matches!(target, Some(IrType::Void));
        let yielded = self.splice_body(&def.body, want_value, target, body_src);

        // 9. UNCONDITIONAL stack truncation back to the snapshot (§3.3 step 8 /
        //    R5) — even when the body escaped via `return`/`break`/`continue` and
        //    `self.terminated` is set. A paired pop would be skipped on the escape
        //    path; truncation is not, so the stack never desyncs and a LATER mixin
        //    call in the same caller (after the escaping one terminated the block)
        //    starts from the correct depths (`mixin_stmts_after_escape` pins this).
        //
        // MX-T4 escape-targets-caller assertion: the splice reuses the live
        // Lowerer, so a body's `return`/`break`/`continue` lowered against the
        // CALLER's `ret_ty`/`loops` — not any synthetic callee. The splice must
        // therefore leave `ret_ty` and the `loops` DEPTH exactly as it found them
        // (it only ever reads `self.loops.last()` for an escape, never pushes a
        // caller loop). Read the frame's snapshots back (the `MixinFrame` fields
        // MX-T3 recorded for exactly this): assert `ret_ty` is unchanged and
        // DEFENSIVELY restore `self.loops` to the snapshotted caller depth (R5: a
        // body that opened a loop it failed to close — shouldn't happen — must not
        // desync a later caller mixin call).
        let frame = self.mixin_stack[mixin_snap];
        debug_assert_eq!(
            self.ret_ty, frame.caller_ret_ty,
            "mixin splice must not mutate the caller's ret_ty (escape targets caller)"
        );
        debug_assert_eq!(
            loops_snap, frame.caller_loops_len,
            "MixinFrame.caller_loops_len must equal the pre-splice loop depth"
        );
        self.scopes.truncate(scopes_snap);
        self.defers.truncate(defers_snap);
        self.scope_allocs.truncate(scope_allocs_snap);
        self.loops.truncate(frame.caller_loops_len);
        self.mixin_stack.truncate(mixin_snap);

        // 10. Result. A value-yielding call returns the captured yield (or, after
        //     an always-escaping body where `terminated` is set, a dead-code
        //     `undef` of the result type — §3.6). A statement-context call
        //     returns unit/Void.
        match yielded {
            Some((v, t)) => Some((v, t)),
            None => Some((undef(IrType::Void), IrType::Void)),
        }
    }

    /// MX-T3 splice helper: lower a mixin body into the current lowering and, when
    /// `want_value`, capture its yield into a pre-alloca'd result slot guarded by
    /// `!terminated` (mixins.md §3.5/§3.6). Returns `Some((loaded, ty))` for a
    /// value-yielding splice, `None` for a statement-context splice (no yield).
    ///
    /// Block-trailing-yield: a `MethodBody::Block` lowers every statement BEFORE
    /// the trailing one normally; the trailing bare `Stmt::Expr` is NOT discarded
    /// (the normal block behavior) but lowered and STORED into the result slot,
    /// guarded by `!self.terminated` (so a `return`/`break` earlier in the block
    /// doesn't store dead). An `=> expr` body stores its single operand likewise.
    fn splice_body(
        &mut self,
        body: &MethodBody,
        want_value: bool,
        target: Option<IrType>,
        body_src: &str,
    ) -> Option<(Value, IrType)> {
        // The trailing yield expression (the value form) and the leading
        // statements to lower first.
        let (lead, trailing): (&[Stmt], Option<&Expr>) = match body {
            MethodBody::Expr(e) => (&[], Some(e)),
            MethodBody::Block(Stmt::Block { stmts, .. }) => match stmts.split_last() {
                Some((Stmt::Expr { expr, .. }, head)) => (head, Some(expr)),
                // A block whose last statement is NOT a bare expr (e.g. ends in a
                // `return`): no trailing yield — lower every statement as-is.
                _ => (stmts.as_slice(), None),
            },
            // A non-block, non-expr body (a single `Stmt` from a local mixin that
            // is not a block): lower it as one statement, no yield.
            MethodBody::Block(single) => {
                self.stmt(single, body_src);
                return None;
            }
            MethodBody::None => return None,
        };

        if !want_value {
            // Statement context (§3.5): splice all statements; discard the
            // trailing value (lower it for side-effects only). No result slot.
            for s in lead {
                self.stmt(s, body_src);
                if self.terminated {
                    return None;
                }
            }
            if let Some(e) = trailing
                && !self.terminated
            {
                self.expr(e, body_src);
            }
            return None;
        }

        // Expression context: lower the leading statements first, then the yield.
        // We need the result slot type before storing. If the call site gave a
        // target type, alloca it up front; otherwise discover it from the yield's
        // lowered type (single-pass: lower the yield, then alloca its type).
        for s in lead {
            self.stmt(s, body_src);
            if self.terminated {
                // The body escaped before the yield (e.g. an unconditional
                // `return` in a leading statement). The post-splice load is dead
                // code; yield an `undef` of the best-known result type (§3.6).
                let ty = target.unwrap_or(IrType::I64);
                return Some((undef(ty), ty));
            }
        }
        let Some(yield_expr) = trailing else {
            // A value was wanted but the block has no trailing yield (it ended in
            // a terminator handled above, or was empty). Dead/degenerate: yield a
            // default of the target type.
            let ty = target.unwrap_or(IrType::I64);
            return Some((undef(ty), ty));
        };

        match target {
            Some(slot_ty) => {
                let slot = self.fb.alloca(slot_ty);
                if !self.terminated {
                    let (v, t) = self
                        .lower_arg_targeted(slot_ty, yield_expr, body_src)
                        .unwrap_or_else(|| self.expr(yield_expr, body_src));
                    let cv = self.coerce(v, t, slot_ty);
                    if !self.terminated {
                        self.fb.store(slot.clone(), cv);
                    }
                }
                // Load only when reachable; otherwise a dead `undef` (§3.6).
                if self.terminated {
                    Some((undef(slot_ty), slot_ty))
                } else {
                    Some((self.fb.load(slot, slot_ty), slot_ty))
                }
            }
            None => {
                // Untargeted: lower the yield to learn its type, alloca that, and
                // round-trip through the slot (keeps the value an alloca-backed
                // load — uniform with the targeted path; the store/load dominate).
                let (v, t) = self.expr(yield_expr, body_src);
                if self.terminated {
                    return Some((undef(t), t));
                }
                let slot = self.fb.alloca(t);
                self.fb.store(slot.clone(), v);
                Some((self.fb.load(slot, t), t))
            }
        }
    }

    /// MX-T3 gate-widening helper (mixins.md §3.4): whether EVERY free value name
    /// in `def`'s body resolves to a caller local/param in the LIVE Lowerer scope.
    /// `body_has_free_name` (the static gate) declines any bare value ident that
    /// is neither a param nor a body-local; this re-admits exactly the supported
    /// caller-binding case — a free name that names a caller local/param the
    /// splice can bind because it reuses the live scope. Returns `false` (decline
    /// stands) if any free name is unresolved (an owner field/static like `mA`/
    /// `sA`, or a genuinely-undefined name).
    fn all_free_names_resolve(&self, def: &MixinDef, body_src: &str) -> bool {
        // The names bound INSIDE the body (its params + block-body locals) — the
        // same set `body_has_free_name` excludes.
        let mut bound: HashSet<String> = def.params.iter().map(|p| p.name.clone()).collect();
        if let MethodBody::Block(s) = &def.body {
            collect_body_local_names(s, body_src, &mut bound);
        }
        let mut free: Vec<String> = Vec::new();
        let mut collect = |e: &Expr| collect_free_names(e, &bound, body_src, &mut free);
        match &def.body {
            MethodBody::Expr(e) => collect(e),
            MethodBody::Block(s) => for_each_stmt_expr(s, &mut collect),
            MethodBody::None => {}
        }
        // Every free name must resolve as a caller local/param.
        free.iter().all(|n| self.lookup(n).is_some())
    }

    /// Phase 1 of two-phase target-typed arg resolution (§3.1): walk `args`
    /// left-to-right; lower each **concrete** arg eagerly via [`Self::arg_value`]
    /// (same side-effect order as the eager path), caching `Some((Value, IrType))`
    /// at its index; leave each **pending** dot-form a `None` hole (it is lowered
    /// in [`Self::finish_args`] against its resolved param type). Returns the
    /// cached partial values (parallel to `args`, `None` at pending slots) and the
    /// sparse `ArgShape` vector resolution scores against
    /// ([`pick_overload_partial`] / [`StructTable::ctor_for_partial`]): a concrete
    /// slot is `Concrete(ty)`, a pending slot is `Pending(kind)`.
    ///
    /// Runs **exactly once** per call site (the resolved sub-path then calls
    /// `finish_args` once), so a pending arg is never lowered during a non-taken
    /// resolution probe. Wired into `lower_method_call`'s `has_pending` fork (TA-3).
    fn lower_args_phase1<'e>(
        &mut self,
        args: &'e [Expr],
        src: &'e str,
    ) -> (Vec<Option<(Value, IrType)>>, Vec<ArgShape<'e>>) {
        let mut partial: Vec<Option<(Value, IrType)>> = Vec::with_capacity(args.len());
        let mut shapes: Vec<ArgShape<'e>> = Vec::with_capacity(args.len());
        for a in args {
            if let Some(kind) = pending_kind(a, src) {
                // Pending: do NOT lower now; record its shape for resolution.
                partial.push(None);
                shapes.push(ArgShape::Pending(kind));
            } else {
                // Concrete: lower eagerly in source order (incl. ref/out via
                // `arg_value`), caching the value and its type.
                let (v, t) = self.arg_value(a, src);
                partial.push(Some((v, t)));
                shapes.push(ArgShape::Concrete(t));
            }
        }
        (partial, shapes)
    }

    /// Phase 2 of two-phase resolution (§3.1/§3.8): the single in-source-order
    /// emission pass. Walks arg indices `0..n` once; a **concrete** slot takes its
    /// cached `partial` value and coerces it to its resolved param type; a
    /// **pending** slot lowers NOW via [`Self::lower_arg_targeted`] against that
    /// param type, then coerces. `formal` is the param list **already sliced to
    /// exclude `this`** (the caller passes `&sig.params[1..]` for an instance call,
    /// `&sig.params[..]` for static/generic/ctor-after-`this`), matching the
    /// [`Self::pack_variadic_args`] contract. `variadic` is `Some(elem)` for a
    /// `params T[]` tail (pending tail slots target `elem`).
    ///
    /// **Arity-bounds safety:** asserts `args.len()` (== `partial.len()`) lies in
    /// `[fixed, fixed + variadic_slack]` of `formal` and recovers gracefully — a
    /// param index past `formal` falls back to the cached/I64 type rather than an
    /// unguarded `formal[i]` OOB. **Diagnostic recovery (§3.4):** a pending slot
    /// whose resolved param can't be target-typed recovers with `undef(param_ty)`
    /// (the *param* type, never a silent `undef(I64)` that would mis-coerce into a
    /// struct slot). Runs **exactly once** per call. Wired into `lower_method_call`'s
    /// `has_pending` fork (TA-3).
    /// N10: lower a parameter's default value (its source text, re-parsed)
    /// against the parameter's type.
    fn lower_default(&mut self, text: &str, param_ty: IrType) -> Value {
        let (e, pd) = newbf_parser::parse_expr(text, FileId(0));
        if !pd.is_empty() {
            return undef(param_ty);
        }
        let (v, t) = self
            .lower_arg_targeted(param_ty, &e, text)
            .unwrap_or_else(|| self.expr(&e, text));
        self.coerce(v, t, param_ty)
    }

    /// N10: append the defaults of the explicit params after the `given`
    /// explicit arguments of a call to `sig` (no-op for a full call).
    fn append_defaults(&mut self, sig: &MethodSig, given: usize, call_args: &mut Vec<Value>) {
        if sig.variadic.is_some() {
            return;
        }
        let lead = usize::from(sig.is_instance);
        let formal: Vec<IrType> = sig.params[lead..].to_vec();
        for (i, &pt) in formal.iter().enumerate().skip(given) {
            let Some(Some(text)) = sig.defaults.get(i).cloned() else { break };
            let v = self.lower_default(&text, pt);
            call_args.push(v);
        }
    }

    /// N13: the int-backed enum each explicit parameter of `full_name` declares.
    fn enum_hints_of(&self, full_name: &str) -> Vec<Option<String>> {
        self.structs.param_enum_tys.get(full_name).map_or_else(Vec::new, |v| {
            v.iter()
                .map(|n| {
                    (self.structs.enums.contains_key(n.as_str()) && !self.structs.payload_enums.contains_key(n.as_str()))
                        .then(|| n.clone())
                })
                .collect()
        })
    }

    fn finish_args(
        &mut self,
        formal: &[IrType],
        variadic: Option<IrType>,
        partial: Vec<Option<(Value, IrType)>>,
        args: &[Expr],
        src: &str,
        defaults: &[Option<String>],
    ) -> Vec<Value> {
        debug_assert_eq!(
            partial.len(),
            args.len(),
            "finish_args: partial cache must be parallel to args"
        );
        let hints = std::mem::take(&mut self.arg_enum_hints);
        // The number of fixed (non-variadic-tail) params. For a variadic method
        // the last `formal` entry is the `T[]` slot, so `fixed = formal.len() - 1`
        // and every arg past it targets `elem`. For a normal method every arg
        // targets `formal[i]`. Arity should already have been checked by
        // resolution; assert the lower bound and recover above it.
        let fixed = match variadic {
            Some(_) => formal.len().saturating_sub(1),
            None => formal.len(),
        };
        debug_assert!(
            args.len() >= fixed,
            "finish_args: fewer args ({}) than fixed params ({fixed})",
            args.len()
        );
        // Lower/coerce every slot to a fully-concrete (Value, IrType) in source
        // order, then hand to `pack_variadic_args` (variadic) or emit directly.
        let mut lowered: Vec<(Value, IrType)> = Vec::with_capacity(args.len());
        for (i, a) in args.iter().enumerate() {
            // The param type this slot targets: a fixed param's declared type, or
            // the variadic element for a tail slot. If `i` somehow exceeds the
            // formal arity (arity-recovery), fall back to the cached/I64 type so we
            // never index `formal` out of bounds.
            let param_ty: IrType = if i < fixed {
                formal[i]
            } else if let Some(elem) = variadic {
                elem
            } else {
                // Past the formal arity with no variadic: recover with the cached
                // concrete type (or I64 for a pending hole) — no OOB.
                partial[i].as_ref().map(|(_, t)| *t).unwrap_or(IrType::I64)
            };
            let (v, t) = match &partial[i] {
                // Concrete: take the Phase-1 value, coerce to the resolved param.
                Some((v, t)) => (v.clone(), *t),
                // Pending: lower NOW against the resolved param type, with the
                // §3.4 diagnostic recovery (recover carrying the *param* type).
                // N13: a bare `.A` for an int-backed enum parameter.
                None if matches!(strip_parens(a), Expr::DotIdent { .. })
                    && !matches!(param_ty, IrType::Struct(_))
                    && let Some(Some(e)) = hints.get(i) =>
                {
                    let e = e.clone();
                    self.expr_enum_hinted(a, Some(&e), src)
                }
                None => self.lower_arg_targeted(param_ty, a, src).unwrap_or_else(|| {
                    // No diagnostic sink in this lowerer; recover with the param
                    // type (not a silent undef(I64)) so coercion below is a no-op
                    // and downstream IR stays type-correct.
                    (undef(param_ty), param_ty)
                }),
            };
            lowered.push((self.coerce(v, t, param_ty), param_ty));
        }
        // N10: lower the defaults of omitted trailing params. Each default is
        // re-parsed from its source text and lowered against its param type.
        if variadic.is_none() && args.len() < formal.len() {
            for (i, &param_ty) in formal.iter().enumerate().skip(args.len()) {
                let Some(Some(text)) = defaults.get(i) else { break };
                let v = self.lower_default(text, param_ty);
                lowered.push((v, param_ty));
            }
        }
        match variadic {
            // Pack the fixed leading args + the tail into a fresh `T[]`. The
            // values are already coerced to their param types; `pack_variadic_args`
            // re-coerces (a no-op) and builds the array.
            Some(elem) => self.pack_variadic_args(formal, elem, lowered),
            None => lowered.into_iter().map(|(v, _)| v).collect(),
        }
    }

    /// Construct a `.Case(args)` / bare `.Case` initializer against a *known
    /// target type* (a local's declared type, a return type). Unlike
    /// [`Self::try_enum_construct_dot`] this resolves the enum by the target — not
    /// by uniqueness — so it disambiguates `.Some(40)` between `Option<int32>` and
    /// `Option<bool>`. `None` if the target isn't a payload enum or `e` isn't a
    /// leading-dot case form (the caller then evaluates `e` normally).
    fn try_target_typed_enum(
        &mut self,
        target: IrType,
        e: &Expr,
        src: &str,
    ) -> Option<(Value, IrType)> {
        let IrType::Struct(id) = target else {
            return None;
        };
        if !self.structs.enum_cases.contains_key(&id) {
            return None;
        }
        let (case, args): (&str, &[Expr]) = match e {
            Expr::Call { callee, args, .. } => match &**callee {
                Expr::DotIdent { name, .. } => (name.text(src), args.as_slice()),
                _ => return None,
            },
            Expr::DotIdent { name, .. } => (name.text(src), &[]),
            _ => return None,
        };
        let (disc, ptys) = {
            let cases = self.structs.enum_cases.get(&id)?;
            let (_, disc, ptys) = cases.iter().find(|(n, _, _)| n == case)?;
            (*disc, ptys.clone())
        };
        Some(self.build_enum_value(id, disc, &ptys, args, src))
    }

    /// Target-typed `.Case(args)` / bare `.Case` (a `DotIdent`, no enum-name
    /// prefix) → construct the unique payload enum owning that case. `None` if the
    /// case is unknown or ambiguous.
    fn try_enum_construct_dot(
        &mut self,
        case: &str,
        args: &[Expr],
        src: &str,
    ) -> Option<(Value, IrType)> {
        let (id, disc, ptys) = self.payload_enum_for_case(case)?;
        Some(self.build_enum_value(id, disc, &ptys, args, src))
    }

    /// Lower a `match`/`switch` whose scrutinee is a payload-enum struct: spill the
    /// value so its fields are addressable, load its `$disc`, then test each arm's
    /// case discriminant; in a matched arm, bind its payload fields (`$p{j}`) to the
    /// pattern's binding names before running the body. Mirrors the value-switch's
    /// block + `break` structure (a patternless arm is the default; no fallthrough).
    ///
    /// The scrutinee may be the enum *value* (`Struct(id)` — a local/field) or a
    /// *pointer* to it (`Ref(id)` — `this` inside an enum instance method, the
    /// MX-T4.5 `switch (this)` shape). Both resolve to a body address: a value is
    /// spilled into a fresh slot; a pointer is already the body address. Mirrors
    /// `case_test`'s value/pointer handling so a generic enum instance method that
    /// `switch (this)` lowers + monomorphizes + binds payloads correctly.
    fn lower_enum_match(&mut self, sv: Value, sty: IrType, id: StructId, arms: &[SwitchArm], src: &str) {
        let i32t = IrType::Int {
            bits: 32,
            signed: true,
        };
        let slot = match sty {
            // A pointer scrutinee (`switch (this)`) is already the body address.
            IrType::Ref(_) => sv,
            // A value scrutinee is spilled so its fields are addressable.
            _ => {
                let slot = self.fb.alloca(IrType::Struct(id));
                self.fb.store(slot.clone(), sv);
                slot
            }
        };
        let disc_addr = self.fb.field_addr(slot.clone(), id, 0);
        let disc = self.fb.load(disc_addr, i32t);

        let exit = self.fb.create_block("match.exit");
        let body_blocks: Vec<BlockId> = (0..arms.len())
            .map(|i| self.fb.create_block(format!("match.case{i}")))
            .collect();
        let default_target = arms
            .iter()
            .position(|a| a.pattern.is_none())
            .map(|i| body_blocks[i])
            .unwrap_or(exit);
        let cont = self.loops.last().map(|&(c, _, _)| c).unwrap_or(exit);

        let case_idxs: Vec<usize> = (0..arms.len())
            .filter(|&i| arms[i].pattern.is_some())
            .collect();
        if case_idxs.is_empty() {
            self.fb.br(default_target);
            self.terminated = true;
        }
        for (chain_i, &arm_i) in case_idxs.iter().enumerate() {
            let pat = arms[arm_i].pattern.as_ref().unwrap();
            // The discriminant this arm matches — `None` ⇒ not a known case ⇒ never
            // matches (branch straight to the next test).
            let want = enum_pattern(pat, src).and_then(|(case, _)| {
                self.structs
                    .enum_cases
                    .get(&id)
                    .and_then(|cs| cs.iter().find(|(n, _, _)| *n == case).map(|(_, d, _)| *d))
            });
            let last = chain_i + 1 == case_idxs.len();
            let next = if last {
                default_target
            } else {
                self.fb.create_block("match.test")
            };
            match want {
                Some(d) if arms[arm_i].guard.is_some() => {
                    // Guarded arm: the discriminant must match *and* the `when`
                    // guard must hold. On a disc match, jump to a guard block that
                    // binds the payload (so the guard can read it), evaluates the
                    // guard, and branches to the body or on to the next test.
                    let eq = self
                        .fb
                        .cmp(CmpPred::Eq, disc.clone(), Value::int(d as i128, i32t));
                    let guard_b = self.fb.create_block("match.guard");
                    self.fb.cond_br(eq, guard_b, next);
                    self.switch(guard_b);
                    self.scopes.push(HashMap::new());
                    self.bind_enum_payload(&slot, id, pat, src);
                    let g = arms[arm_i].guard.as_ref().unwrap();
                    let (gv, gt) = self.expr(g, src);
                    let gb = self.coerce_bool(gv, gt);
                    self.scopes.pop();
                    self.fb.cond_br(gb, body_blocks[arm_i], next);
                }
                Some(d) => {
                    let eq = self
                        .fb
                        .cmp(CmpPred::Eq, disc.clone(), Value::int(d as i128, i32t));
                    self.fb.cond_br(eq, body_blocks[arm_i], next);
                }
                None => self.fb.br(next),
            }
            self.terminated = true;
            if !last {
                self.switch(next);
            }
        }

        self.loops.push((cont, exit, self.scope_allocs.len()));
        for i in 0..arms.len() {
            self.switch(body_blocks[i]);
            // A fresh scope so a payload binding doesn't leak across arms.
            self.scopes.push(HashMap::new());
            if let Some(pat) = arms[i].pattern.as_ref() {
                self.bind_enum_payload(&slot, id, pat, src);
            }
            for s in &arms[i].body {
                self.stmt(s, src);
                if self.terminated {
                    break;
                }
            }
            if !self.terminated {
                self.fb.br(exit);
            }
            self.scopes.pop();
        }
        self.loops.pop();
        self.switch(exit);
    }

    /// Bind an enum-`match`/`case` pattern's payload `let`-names to their fields
    /// in the scrutinee `slot` (the current scope). Shared by `match` arm bodies
    /// and `when`-guard evaluation. A pattern that isn't an enum-case shape (or
    /// whose case is unknown) binds nothing.
    fn bind_enum_payload(&mut self, slot: &Value, id: StructId, pat: &Expr, src: &str) {
        let Some((case, binds)) = enum_pattern(pat, src) else {
            return;
        };
        let ptys: Vec<IrType> = self
            .structs
            .enum_cases
            .get(&id)
            .and_then(|cs| {
                cs.iter()
                    .find(|(n, _, _)| *n == case)
                    .map(|(_, _, p)| p.clone())
            })
            .unwrap_or_default();
        for (j, bspan) in binds.iter().enumerate() {
            if let Some(&fty) = ptys.get(j) {
                let fa = self.fb.field_addr(slot.clone(), id, (1 + j) as u32);
                self.bind(bspan.text(src), fa, fty, None);
                self.note_payload_cands(bspan.text(src), self.scrut_cands.clone());
            }
        }
    }

    /// N9: the one enum among `cands` that has the bare case `dot` names.
    fn unique_enum_with_case(&self, cands: &[String], dot: &Expr, src: &str) -> Option<String> {
        let Expr::DotIdent { name, .. } = strip_parens(dot) else { return None };
        let mut it = cands
            .iter()
            .filter(|c| self.structs.enums.get(*c).is_some_and(|m| m.contains_key(name.text(src))));
        let first = it.next()?;
        if it.next().is_some() { None } else { Some(first.clone()) }
    }

    /// A `foreach` variable. N9: `for (var (k, v) in d)` (the name span is the
    /// whole `(k, v)`) binds each name to the element's field in order (a
    /// `KeyValuePair`'s `key`/`value`, a tuple's items).
    fn bind_foreach(&mut self, name: Span, slot: Value, ty: IrType, src: &str) {
        let text = name.text(src);
        if !text.starts_with('(') {
            self.bind(text, slot, ty, None);
            return;
        }
        let IrType::Struct(id) = ty else {
            self.diag_at(name, src, "`for (var (a, b) in …)` needs elements that are a tuple or a struct");
            return;
        };
        let mut names = Vec::new();
        let mut start: Option<usize> = None;
        for (i, ch) in text.char_indices().chain(std::iter::once((text.len(), ','))) {
            if ch.is_alphanumeric() || ch == '_' {
                start.get_or_insert(i);
            } else if let Some(st) = start.take() {
                names.push((st, i));
            }
        }
        let nfields = self.structs.defs[id.0 as usize].fields.len();
        if names.len() != nfields {
            self.diag_at(name, src, "the number of names does not match the element's fields");
            return;
        }
        for (i, (a, b)) in names.into_iter().enumerate() {
            let fty = self.structs.defs[id.0 as usize].fields[i].ty;
            let fa = self.fb.field_addr(slot.clone(), id, i as u32);
            let n = &text[a..b];
            if n != "_" {
                self.bind(n, fa, fty, None);
            }
        }
    }

    fn note_payload_cands(&mut self, name: &str, cands: Vec<String>) {
        if cands.is_empty() {
            self.payload_cands.remove(name);
        } else {
            self.payload_cands.insert(name.to_string(), cands);
        }
    }

    /// `x case .Some(let v)` — a boolean case-test that *also* binds any payload
    /// names into the current scope, so the guarded branch can read them
    /// (`if (x case .Some(let v)) { use v; }`). It's one arm of
    /// [`Self::lower_enum_match`] turned into an expression: store the scrutinee,
    /// compare its discriminant against the named case, and bind each payload
    /// field to its `let`-name. A non-enum scrutinee or an unknown case evaluates
    /// to `false` and binds nothing.
    fn case_test(&mut self, lhs: &Expr, pat: &Expr, src: &str) -> (Value, IrType) {
        let (sv, st) = self.expr(lhs, src);
        // N13: `n case .Ok(let v)` on a `Nullable<E>` matches only a present
        // value.
        if let Some(inner) = nullable_inner(self.structs, st) {
            let (has, val) = self.nullable_parts(sv, st);
            let (m, _) = self.case_test_val(lhs, val, inner, pat, src);
            return (self.fb.bin(IrBin::And, has, m, IrType::Bool), IrType::Bool);
        }
        self.case_test_val(lhs, sv, st, pat, src)
    }

    fn case_test_val(&mut self, lhs: &Expr, sv: Value, st: IrType, pat: &Expr, src: &str) -> (Value, IrType) {
        // The scrutinee may be the enum *value* (a local/field, `Struct(id)`) or a
        // *pointer* to it (`this` inside an enum method, `Ref(id)`). Resolve both
        // to (enum id, address-of-body): spill a value into a slot; a pointer is
        // already the body address.
        let (id, addr) = match st {
            IrType::Struct(id) => {
                let slot = self.fb.alloca(st);
                self.fb.store(slot.clone(), sv);
                (id, slot)
            }
            IrType::Ref(id) => (id, sv),
            _ => return (Value::bool(false), IrType::Bool),
        };
        if !self.structs.enum_cases.contains_key(&id) {
            return (Value::bool(false), IrType::Bool);
        }
        let Some((case, binds)) = enum_pattern(pat, src) else {
            return (Value::bool(false), IrType::Bool);
        };
        let Some((disc, ptys)) = self
            .structs
            .enum_cases
            .get(&id)
            .and_then(|cs| cs.iter().find(|(n, _, _)| *n == case))
            .map(|(_, d, p)| (*d, p.clone()))
        else {
            return (Value::bool(false), IrType::Bool);
        };
        let i32t = IrType::Int {
            bits: 32,
            signed: true,
        };
        let disc_addr = self.fb.field_addr(addr.clone(), id, 0);
        let cur = self.fb.load(disc_addr, i32t);
        let eq = self
            .fb
            .cmp(CmpPred::Eq, cur, Value::int(disc as i128, i32t));
        // Bind each payload field to its `let`-name. The address is a stable slot,
        // so the binding is valid even when the case doesn't match — reading it is
        // only meaningful in the matched branch (Beef's contract).
        let cands = self.arg_enums_of_expr(lhs, src);
        for (j, bspan) in binds.iter().enumerate() {
            if let Some(&fty) = ptys.get(j) {
                // N14: copied into an entry-block slot, so the binding
                // dominates its uses also when the test ran on the right
                // side of a short-circuit `&&`.
                let fa = self.fb.field_addr(addr.clone(), id, (1 + j) as u32);
                let fv = self.fb.load(fa, fty);
                let slot = self.fb.alloca(fty);
                self.fb.store(slot.clone(), fv);
                self.bind(bspan.text(src), slot, fty, None);
                self.note_payload_cands(bspan.text(src), cands.clone());
                // N13: a payload declared as an int-backed enum keeps it.
                let declared = self
                    .structs
                    .case_payload_tys
                    .get(&(id, disc))
                    .and_then(|v| v.get(j))
                    .filter(|n| self.structs.enums.contains_key(n.as_str()) && !self.structs.payload_enums.contains_key(n.as_str()))
                    .cloned();
                match declared {
                    Some(e) => {
                        self.enum_locals.insert(bspan.text(src).to_string(), e);
                    }
                    None => {
                        self.enum_locals.remove(bspan.text(src));
                    }
                }
            }
        }
        (eq, IrType::Bool)
    }

    /// `Type.StaticMethod` used as a *value* (not called) → a function pointer:
    /// the method's code address as a `Ptr`. Backs `function R(P) f = Type.M;`.
    /// Only a non-instance (static) method qualifies, and `Type` must be a type
    /// name (not a local).
    fn try_method_ref(&mut self, base: &Expr, name: &str, src: &str) -> Option<(Value, IrType)> {
        if let Expr::Ident(s) = base {
            let tyname = s.text(src);
            if self.lookup(tyname).is_none()
                && let Some(&id) = self.structs.by_name.get(tyname)
            {
                return self.static_method_ref(id, name);
            }
        }
        None
    }

    /// N9: a bare `Add` used as a value inside a type (or a nested type) whose
    /// chain of bases / enclosing types has a static method `Add` → its ref.
    fn bare_method_ref(&mut self, name: &str) -> Option<(Value, IrType)> {
        let start = self.cur_type?;
        let mut outer = Some(start);
        while let Some(o) = outer {
            let mut cur = Some(o);
            while let Some(id) = cur {
                if let Some(r) = self.static_method_ref(id, name) {
                    return Some(r);
                }
                cur = self.structs.bases[id.0 as usize];
            }
            let p = self.structs.prefixes[o.0 as usize].trim_end_matches('.').to_string();
            outer = p.rfind('.').and_then(|cut| {
                let parent = &p[..cut];
                (0..self.structs.prefixes.len())
                    .find(|&i| self.structs.prefixes[i].trim_end_matches('.') == parent)
                    .map(|i| StructId(i as u32))
            });
        }
        None
    }

    /// N11: an index expression; `arr[(.)n]` casts `n` to `int`.
    fn index_value(&mut self, e: &Expr, src: &str) -> (Value, IrType) {
        if matches!(strip_parens(e), Expr::Cast { ty: AstType::Var(_), .. })
            && let Some(r) = self.lower_arg_targeted(IrType::I64, e, src)
        {
            return r;
        }
        self.expr(e, src)
    }

    /// N11: a fixed-size array value from its elements (`.(1, 2)`); a tuple
    /// element `(1, 2)` initializes a nested array.
    fn lower_sized_init(&mut self, target: IrType, args: &[Expr], at: &Expr, src: &str) -> (Value, IrType) {
        let IrType::Struct(id) = target else { return (zero_of(target), target) };
        let (elem, n) = self.structs.sized_info[&id];
        if args.len() as u64 > n {
            self.diag_at(at.span(), src, "too many elements for this fixed-size array");
        }
        let slot = self.fb.alloca(target);
        self.fb.store(slot.clone(), zero_of(target));
        for (i, a) in args.iter().enumerate().take(n as usize) {
            let (v, t) = if let Expr::Tuple { elems, .. } = strip_parens(a)
                && matches!(elem, IrType::Struct(eid) if self.structs.sized_info.contains_key(&eid))
            {
                self.lower_sized_init(elem, elems, a, src)
            } else {
                self.lower_arg_targeted(elem, a, src)
                    .unwrap_or_else(|| self.expr(a, src))
            };
            let v = self.coerce(v, t, elem);
            let ea = self.fb.elem_addr(slot.clone(), elem, Value::int(i as i128, IrType::I64));
            self.fb.store(ea, v);
        }
        (self.fb.load(slot, target), target)
    }

    /// N11: a bare call `Log(5)` inside a nested type (or its bases) to a
    /// static method of an enclosing type.
    fn outer_static_sig(&self, name: &str, arg_tys: &[IrType]) -> Option<MethodSig> {
        let start = self.cur_type?;
        let mut outer = Some(start);
        while let Some(o) = outer {
            let mut cur = Some(o);
            while let Some(id) = cur {
                if let Some(sig) = self.structs.methods[id.0 as usize]
                    .get(name)
                    .and_then(|c| pick_overload_dflt(c, arg_tys, false))
                    .filter(|s| !s.is_instance)
                {
                    return Some(sig.clone());
                }
                cur = self.structs.bases[id.0 as usize];
            }
            let p = self.structs.prefixes[o.0 as usize].trim_end_matches('.').to_string();
            outer = p.rfind('.').and_then(|cut| {
                let parent = &p[..cut];
                (0..self.structs.prefixes.len())
                    .find(|&i| self.structs.prefixes[i].trim_end_matches('.') == parent)
                    .map(|i| StructId(i as u32))
            });
        }
        None
    }

    fn static_method_ref(&mut self, id: StructId, name: &str) -> Option<(Value, IrType)> {
        {
            if let Some(sig) = self.structs.methods[id.0 as usize]
                .get(name)
                .and_then(|c| c.iter().find(|s| !s.is_instance))
            {
                // FV-T4: a static method `Type.M` has no `$self` param, so calling
                // it through the uniform `code(target, args…)` convention would
                // shift every argument by one. Wrap it in a de-duplicated
                // `$mref$<full>($self /*ignored*/, P…){ return <full>(P…); }`
                // thunk and return the thunk's bare `Ptr` address (it coerces to
                // `Func${code, target=null}` at the boundary like a non-capturing
                // lambda). The thunk is emitted once in the emit pass.
                let thunk_sym = format!("$mref${}", sig.full_name);
                self.structs
                    .method_ref_thunks
                    .borrow_mut()
                    .entry(sig.full_name.clone())
                    .or_insert_with(|| MethodRefThunk {
                        thunk_sym: thunk_sym.clone(),
                        callee: sig.full_name.clone(),
                        ret: sig.ret,
                        params: sig.params.clone(),
                        bound: false,
                    });
                return Some((self.fb.global_addr(thunk_sym), IrType::Ptr));
            }
        }
        None
    }

    /// FV-T5: a BOUND instance method ref `obj.M` in a value position (e.g. passed
    /// to a HOF). The base is an *instance* (a local/field/`this`/rvalue of a class
    /// type), distinguishing this from the static `Type.M` path (whose base names a
    /// registered type — handled by [`try_method_ref`]). Builds a `Func$ { code =
    /// $mrefb$<full>, target = receiver body pointer }`: the de-duplicated thunk
    /// `$mrefb$<full>($self, P…){ return ((T)$self).M(P…); }` forwards `$self` as
    /// the receiver `this`, so the bound method runs on the right object.
    ///
    /// **Class receivers only** (Risk 7.9): a class `this` is a body `Ptr`, ABI-
    /// identical to the convention's `$self` `Ptr`, so the cast is implicit. A
    /// value-struct / `mut` / `ref` receiver needs a different `$self`-forwarding
    /// mode (pass-by-address with the receiver's mode) — that is declined here
    /// (returns `None`, no miscompile) and deferred. Virtual dispatch through a
    /// bound ref is also deferred: this binds the concrete `full_name` (so the
    /// test uses a non-virtual method).
    fn try_bound_method_ref(
        &mut self,
        base: &Expr,
        name: &str,
        src: &str,
    ) -> Option<(Value, IrType)> {
        // A static `Type.M` ref (base names a registered type) is handled by
        // `try_method_ref` — only take this path when the base is an instance.
        if let Expr::Ident(s) = base
            && self.lookup(s.text(src)).is_none()
            && self.structs.by_name.contains_key(s.text(src))
        {
            return None;
        }
        let (body_ptr, owner) = self.struct_base(base, src)?;
        // Risk 7.9: class receivers only in this slice. A value-struct / mut / ref
        // receiver needs a different `$self` forwarding mode — decline cleanly.
        if !matches!(self.structs.kinds[owner.0 as usize], StructKind::Ref) {
            return None;
        }
        // Resolve a non-static instance method `M` on the receiver's class.
        let sig = self.structs.methods[owner.0 as usize]
            .get(name)
            .and_then(|c| c.iter().find(|s| s.is_instance))?
            .clone();
        // `params[0]` is the leading `this` (a `Ref(owner)`); the thunk's explicit
        // params are the rest. The thunk forwards `$self` (the receiver) as `this`.
        let explicit: Vec<IrType> = sig.params.get(1..).unwrap_or(&[]).to_vec();
        let thunk_sym = format!("$mrefb${}", sig.full_name);
        self.structs
            .method_ref_thunks
            .borrow_mut()
            .entry(thunk_sym.clone())
            .or_insert_with(|| MethodRefThunk {
                thunk_sym: thunk_sym.clone(),
                callee: sig.full_name.clone(),
                ret: sig.ret,
                params: explicit,
                bound: true,
            });
        let code = self.fb.global_addr(thunk_sym);
        let fv = self.build_func_value(code, body_ptr);
        Some((fv, IrType::Struct(self.structs.func_struct)))
    }

    /// IT-T1: emit a direct instance-method call against an already-lowered
    /// receiver *pointer* (a place / body pointer), NOT an `&Expr`. The
    /// `lower_method_call` entry point recovers its receiver from an AST node
    /// (`struct_base` → `lvalue`), so it cannot be fed a manufactured `Value`;
    /// this is the place-based form `foreach`'s enumerator protocol needs
    /// (`MoveNext`/`Current`/`Dispose` on the `e_slot` address). Models the
    /// resolution/coercion tail of `lower_method_call` + the auto-getter /
    /// `try_property_get` precedent: prepend `this_ptr` for an instance method,
    /// then coerce each explicit arg against `sig.params[1..]`. A single direct
    /// `fb.call` against the mangled symbol — no SSA value crosses a block edge
    /// (R13), and the same `this_ptr` is reused across calls so a value-struct
    /// enumerator's mutated state persists (R6).
    fn call_instance_on_ptr(
        &mut self,
        sig: &MethodSig,
        this_ptr: Value,
        args: Vec<(Value, IrType)>,
    ) -> (Value, IrType) {
        let mut call_args = Vec::with_capacity(args.len() + 1);
        if sig.is_instance {
            call_args.push(this_ptr);
        }
        for (i, (v, t)) in args.into_iter().enumerate() {
            // Explicit params start past the leading `this` for an instance method.
            let pidx = if sig.is_instance { i + 1 } else { i };
            let pt = sig.params.get(pidx).copied().unwrap_or(t);
            call_args.push(self.coerce(v, t, pt));
        }
        let r = self.fb.call(sig.full_name.clone(), call_args, sig.ret);
        (r, sig.ret)
    }

    /// `obj.Name` where `Name` is not a field but the receiver's type defines a
    /// `get_Name` instance method (a computed property): emit the getter call.
    /// Uses `struct_base` for the receiver (a *pointer* to the body) — exactly
    /// as `lower_method_call` does — so value-struct receivers pass an address,
    /// not an aggregate value.
    fn try_property_get(&mut self, base: &Expr, name: &str, src: &str) -> Option<(Value, IrType)> {
        let (body_ptr, owner) = self.struct_base(base, src)?;
        let getter = self.structs.methods[owner.0 as usize]
            .get(&format!("get_{name}"))
            .and_then(|c| pick_overload(c, &[], true))?
            .clone();
        let mut call_args = Vec::new();
        if getter.is_instance {
            call_args.push(body_ptr);
        }
        Some((
            self.fb.call(getter.full_name, call_args, getter.ret),
            getter.ret,
        ))
    }

    /// `obj[i]` for a user type with an indexer → call its `get_this(this,
    /// idx…)`. The receiver's body pointer is the leading `this`; the bracket
    /// args follow, coerced to the getter's parameter types. `None` if the
    /// receiver isn't a struct/class or has no matching indexer getter.
    fn try_indexer_get(
        &mut self,
        base: &Expr,
        args: &[Expr],
        src: &str,
    ) -> Option<(Value, IrType)> {
        let (body_ptr, owner) = self.struct_base(base, src)?;
        let arg_vals: Vec<(Value, IrType)> = args.iter().map(|a| self.expr(a, src)).collect();
        let arg_tys: Vec<IrType> = arg_vals.iter().map(|(_, t)| *t).collect();
        let getter = self.structs.methods[owner.0 as usize]
            .get("get_this")
            .and_then(|c| pick_overload(c, &arg_tys, true))?
            .clone();
        let mut call_args = vec![body_ptr];
        for (i, (v, t)) in arg_vals.into_iter().enumerate() {
            let pt = getter.params.get(i + 1).copied().unwrap_or(t);
            call_args.push(self.coerce(v, t, pt));
        }
        Some((
            self.fb.call(getter.full_name, call_args, getter.ret),
            getter.ret,
        ))
    }

    /// `obj[i] = v` for a user type with an indexer → call `set_this(this, idx…,
    /// value)`. `None` if there's no matching indexer setter.
    fn try_indexer_set(
        &mut self,
        base: &Expr,
        args: &[Expr],
        rhs: Value,
        rhs_ty: IrType,
        src: &str,
    ) -> Option<(Value, IrType)> {
        let (body_ptr, owner) = self.struct_base(base, src)?;
        let arg_vals: Vec<(Value, IrType)> = args.iter().map(|a| self.expr(a, src)).collect();
        let arg_tys: Vec<IrType> = arg_vals
            .iter()
            .map(|(_, t)| *t)
            .chain(std::iter::once(rhs_ty))
            .collect();
        let setter = self.structs.methods[owner.0 as usize]
            .get("set_this")
            .and_then(|c| pick_overload(c, &arg_tys, true))?
            .clone();
        let mut call_args = vec![body_ptr];
        for (i, (v, t)) in arg_vals.into_iter().enumerate() {
            let pt = setter.params.get(i + 1).copied().unwrap_or(t);
            call_args.push(self.coerce(v, t, pt));
        }
        let val_pty = *setter.params.last().unwrap();
        let val = self.coerce(rhs, rhs_ty, val_pty);
        call_args.push(val.clone());
        self.fb.call(setter.full_name, call_args, IrType::Void);
        Some((val, val_pty))
    }

    /// `obj[i] op= v` → `set_this(obj, i, get_this(obj, i) op v)`. Reads the
    /// element through the indexer getter, combines it (operator overload for a
    /// user type, `arith` for a scalar), and writes it back through the setter,
    /// evaluating the receiver and index args once. `None` if the type has no
    /// matching get+set indexer pair.
    fn try_indexer_compound(
        &mut self,
        astbin: AstBin,
        base: &Expr,
        args: &[Expr],
        rhs: Value,
        rhs_ty: IrType,
        src: &str,
    ) -> Option<(Value, IrType)> {
        let (body_ptr, owner) = self.struct_base(base, src)?;
        let arg_vals: Vec<(Value, IrType)> = args.iter().map(|a| self.expr(a, src)).collect();
        let arg_tys: Vec<IrType> = arg_vals.iter().map(|(_, t)| *t).collect();
        let getter = self.structs.methods[owner.0 as usize]
            .get("get_this")
            .and_then(|c| pick_overload(c, &arg_tys, true))?
            .clone();
        let pty = getter.ret;
        let set_tys: Vec<IrType> = arg_tys
            .iter()
            .copied()
            .chain(std::iter::once(pty))
            .collect();
        let setter = self.structs.methods[owner.0 as usize]
            .get("set_this")
            .and_then(|c| pick_overload(c, &set_tys, true))?
            .clone();
        // Read the current element through the getter.
        let mut get_args = vec![body_ptr.clone()];
        for (i, (v, t)) in arg_vals.iter().enumerate() {
            let pt = getter.params.get(i + 1).copied().unwrap_or(*t);
            let cv = self.coerce(v.clone(), *t, pt);
            get_args.push(cv);
        }
        let cur = self.fb.call(getter.full_name, get_args, pty);
        // Combine `cur op rhs` (operator overload for a user type, else numeric).
        let combined = if matches!(pty, IrType::Struct(_) | IrType::Ref(_))
            && let Some(sym) = operator_symbol(astbin)
            && let Some((res, _)) =
                self.try_operator_overload(sym, cur.clone(), pty, rhs.clone(), rhs_ty)
        {
            res
        } else {
            let v = self.coerce(rhs, rhs_ty, pty);
            self.arith(astbin, cur, v, pty)
        };
        // Write it back through the setter.
        let mut set_args = vec![body_ptr];
        for (i, (v, t)) in arg_vals.iter().enumerate() {
            let pt = setter.params.get(i + 1).copied().unwrap_or(*t);
            let cv = self.coerce(v.clone(), *t, pt);
            set_args.push(cv);
        }
        set_args.push(combined.clone());
        self.fb.call(setter.full_name, set_args, IrType::Void);
        Some((combined, pty))
    }

    /// The element type of a typed-pointer base expression (`T* p` → `T`), for
    /// indexing. Resolves pointer locals/params (and through parens) today.
    fn ptr_elem_of(&self, e: &Expr, src: &str) -> Option<IrType> {
        match e {
            Expr::Paren { inner, .. } => self.ptr_elem_of(inner, src),
            // N11: `(float*)p` points at a `float` (`*((float*)&x) = v`).
            Expr::Cast { ty: AstType::Pointer { inner, .. }, .. } => {
                match lower_ty_env(inner, src, self.structs, self.env) {
                    IrType::Void => Some(IrType::U8),
                    t => Some(t),
                }
            }
            Expr::Ident(s) => self.lookup_elem(s.text(src)).or_else(|| {
                // N9: a bare static of the enclosing type (or a base/outer).
                if self.lookup(s.text(src)).is_some() {
                    return None;
                }
                match self.bare_member(s.text(src))? {
                    BareName::Static(sym, _) => self.structs.static_elems.get(&sym).copied(),
                    BareName::Field => self.ptr_elem_of(&implicit_this_member(*s), src),
                    BareName::Property => None,
                }
            }),
            // A pointer *field*: `obj.buf[i]` / `this.buf[i]`.
            Expr::Member { base, name, .. } => {
                // N9: `Type.sArr` — a static's element type.
                if let Some(p) = dotted_path(base, src)
                    && self.lookup(p.split('.').next().unwrap_or("")).is_none()
                {
                    let sym = format!("{p}.{}", name.text(src));
                    if let Some(&el) = self.structs.static_elems.get(&sym) {
                        return Some(el);
                    }
                }
                let owner = self.expr_struct_id(base, src)?;
                let fname = name.text(src);
                let fidx = self.structs.defs[owner.0 as usize]
                    .fields
                    .iter()
                    .position(|f| f.name == fname)?;
                self.structs.field_elems[owner.0 as usize][fidx]
            }
            _ => None,
        }
    }

    /// The struct/reference type id of an expression, by *static* type — emits
    /// no code. Resolves `this`, locals/params, and (nested) fields, so member
    /// and index resolution can find the owning layout.
    fn expr_struct_id(&self, e: &Expr, src: &str) -> Option<StructId> {
        let ty = match e {
            Expr::Paren { inner, .. } => return self.expr_struct_id(inner, src),
            Expr::This(_) => self.this_slot.as_ref().map(|(_, t)| *t)?,
            Expr::Ident(s) => match self.lookup(s.text(src)) {
                // N11: a `T*` local reaches `T`'s members (`p.mData[0]`).
                Some((_, IrType::Ptr)) => match self.lookup_elem(s.text(src)) {
                    Some(t @ IrType::Struct(_)) => t,
                    _ => return None,
                },
                Some((_, t)) => t,
                // N4: a bare field of `this`.
                None if matches!(self.bare_member(s.text(src)), Some(BareName::Field)) => {
                    return self.expr_struct_id(&implicit_this_member(*s), src);
                }
                None => return None,
            },
            Expr::Member { base, name, .. } => {
                let owner = self.expr_struct_id(base, src)?;
                let fname = name.text(src);
                let fidx = self.structs.defs[owner.0 as usize]
                    .fields
                    .iter()
                    .position(|f| f.name == fname)?;
                self.structs.defs[owner.0 as usize].fields[fidx].ty
            }
            // N11: an element of a fixed-size array.
            Expr::Index { base, args, .. } if args.len() == 1 => {
                let id = self.expr_struct_id(base, src)?;
                self.structs.sized_info.get(&id)?.0
            }
            _ => return None,
        };
        match ty {
            IrType::Struct(id) | IrType::Ref(id) => Some(id),
            _ => None,
        }
    }

    /// Resolve the base of a member access to `(body_pointer, struct_id)`.
    /// A value struct's place *is* its body; a class reference's place holds a
    /// pointer, so load it to reach the heap body.
    fn struct_base(&mut self, base: &Expr, src: &str) -> Option<(Value, StructId)> {
        // N11: `base.X` is `this` seen as the parent class, so `base.Prop`
        // calls the parent's accessor directly (not the override).
        if let Expr::Base(_) = base
            && let Some((slot, this_ty @ IrType::Ref(cur))) = self.this_slot.clone()
            && let Some(parent) = self.structs.bases[cur.0 as usize]
        {
            let this_v = self.fb.load(slot, this_ty);
            return Some((this_v, parent));
        }
        match self.lvalue(base, src) {
            Some((place, IrType::Struct(id))) => Some((place, id)),
            // IT-T4: the `Ref` arm returns `(body, id)` for BOTH class and
            // interface receivers (an interface-typed value is `Ref(iface_id)`,
            // IT-T1) — no gating on class-ness. So an interface lvalue's body
            // pointer reaches the interface-dispatch branch in `lower_method_call`.
            Some((place, IrType::Ref(id))) => {
                let body = self.fb.load(place, IrType::Ptr);
                Some((body, id))
            }
            // A non-pointer lvalue (a scalar); an interface lvalue is `Ref`, so
            // it never lands here.
            Some(_) => None,
            None => {
                // Non-lvalue base (e.g. `new C().x`): a reference rvalue is
                // itself the body pointer. Also covers an interface-typed rvalue
                // (e.g. a method returning `IShape`) — its `Ref(iface_id)` flows
                // straight through as the body pointer.
                let (v, t) = self.expr(base, src);
                match t {
                    IrType::Ref(id) => Some((v, id)),
                    // N7: a value-struct rvalue (`xs[1].y`, `MakePt().x`):
                    // spill it to a temporary so its fields are addressable.
                    IrType::Struct(id) if id != self.structs.func_struct => {
                        let slot = self.fb.alloca(t);
                        self.fb.store(slot.clone(), v);
                        Some((slot, id))
                    }
                    _ => None,
                }
            }
        }
    }

    /// `new C(...)` → `malloc(sizeof C)` + a zeroed object header, yielding a
    /// `Ref(C)`. The constructor call is deferred (a later sprint); fields are
    /// left at their freshly-allocated (indeterminate) values for now.
    /// The class id a `new` operand constructs: a generic instantiation
    /// (`new Box<int>()`) resolves to its monomorph, otherwise the plain class.
    fn new_class_id(&self, operand: &Expr, src: &str) -> Option<StructId> {
        if let Some((name, args)) = generic_new_parts(operand, src) {
            let argtys: Vec<IrType> = args
                .iter()
                .map(|a| lower_ty_env(a, src, self.structs, self.env))
                .collect();
            let mangled = mangle_generic(name, &argtys);
            if let Some(IrType::Ref(id)) = self.structs.ty_of(&mangled) {
                return Some(id);
            }
        }
        let name = ctor_class_name(operand, src)?;
        match self.structs.ty_of(name) {
            Some(IrType::Ref(id)) => Some(id),
            _ => None,
        }
    }

    /// RF-T4: lower `typeof(T)` to the address of T's `%struct.Type` constant.
    ///
    /// Resolve `T` via `lower_ty_env` (the same path `new`/`sizeof` use, so bare
    /// class names and generic applications both resolve). If it names a
    /// user-declared class (`Ref(id)` with `kind == Ref`), emit a `GlobalAddr` of
    /// `type_global_name(prefix(id))` — the per-type Type global the backend
    /// defines — typed `Ref(Type)` (the corlib `Type` struct id) so the metatype
    /// methods resolve. Otherwise (primitive / unresolved generic param /
    /// value-struct in v1) fall back to the never-null `__newbf_type_unknown`
    /// sentinel global. The result is a constant `GlobalAddr` (no operands), so
    /// it trivially dominates every use (SSA-safe — reflection.md §5.2).
    fn lower_typeof(&mut self, ty: &AstType, src: &str) -> (Value, IrType) {
        // The corlib `Type` struct id (looked up once). Absent only when lowering
        // WITHOUT corlib (the verify corpus runs some files standalone); there
        // typeof is unreachable, so a null `Ptr` is harmless.
        let type_id = self.structs.by_name.get("Type").copied();
        let result_ty = type_id.map_or(IrType::Ptr, IrType::Ref);
        let resolved = lower_ty_env(ty, src, self.structs, self.env);
        if let IrType::Ref(id) = resolved
            && matches!(self.structs.kinds[id.0 as usize], StructKind::Ref)
        {
            let g = type_global_name(&self.structs.prefixes[id.0 as usize]);
            return (self.fb.global_addr(g), result_ty);
        }
        // Non-class / unresolved → the registry sentinel (never null).
        (self.fb.global_addr(TYPE_UNKNOWN_GLOBAL.to_string()), result_ty)
    }

    /// The byte size of an IR type as an `i64` — a value struct defers to the IR
    /// `SizeOf` (LLVM DataLayout), scalars/refs are constant-sized.
    fn size_of_ty(&mut self, ty: IrType) -> Value {
        match ty {
            IrType::Struct(id) => self.fb.size_of(id),
            IrType::Bool => Value::int(1, IrType::I64),
            IrType::Int { bits, .. } => Value::int((bits / 8) as i128, IrType::I64),
            IrType::Float { bits } => Value::int((bits / 8) as i128, IrType::I64),
            IrType::Ptr | IrType::Ref(_) => Value::int(8, IrType::I64),
            IrType::Void => Value::int(0, IrType::I64),
        }
    }

    /// The element IR type of an array-`new` size expression `T[n]` whose `base`
    /// names the element type `T`. Resolves a generic type-parameter through the
    /// monomorph env first (so `new T[n]` inside `List<int32>` sizes by `i32`),
    /// then registered types and primitives. `None` if the base isn't a bare name.
    fn array_elem_ty(&self, base: &Expr, src: &str) -> Option<IrType> {
        match base {
            Expr::Paren { inner, .. } => self.array_elem_ty(inner, src),
            // N12: `new .[n]` / `new .[,](…)` — the target's element type.
            Expr::DotIdent { name, .. } if name.text(src) == "." => self.arr_target.or(self.ret_arr_elem),
            Expr::Ident(s) => {
                let name = s.text(src);
                if let Some((_, t)) = self.env.iter().find(|(n, _)| n.as_str() == name) {
                    return Some(*t);
                }
                Some(self.structs.ty_of(name).unwrap_or_else(|| primitive(name)))
            }
            _ => None,
        }
    }

    /// Route a heap allocation through the guard-routable `newbf_alloc` symbol
    /// (memory-safety.md §A1/§A2), replacing the bare `malloc` call. It emits
    /// `newbf_alloc(size: i64, type_id: i32, site_id: i32) -> ptr`.
    ///
    /// `size` is the i64 size value exactly as the old `malloc` call passed it,
    /// and the return `IrType` is preserved per-site (some sites want `Ptr`,
    /// object sites want `Ref(id)`) so downstream typing is unchanged. The
    /// return is the allocation **base** (malloc-like) for every kind — array
    /// header offsetting and the `delete`-side `base = elements − header` stay
    /// at the call sites (the ledger keys, and Thunk-mode CRT free, both want
    /// the base). The constant guard-metadata args are set per `kind`:
    ///
    /// * `type_id = StructId.0` for `Object`, `-1` for `Array`/`Raw`;
    /// * `site_id` = the index of this allocation's [`AllocSite`] in
    ///   [`Module::alloc_sites`] (MS-T7). When `span` is `Some`, a site naming
    ///   `<enclosing function> @ <file>:<line>` is recorded and its index passed;
    ///   when `None` (a synthesized allocation with no user source location) the
    ///   placeholder `site_id = 0` is passed and no site is recorded.
    fn heap_alloc(
        &mut self,
        size: Value,
        kind: AllocKind,
        ret_ty: IrType,
        site: Option<(Span, &str)>,
    ) -> Value {
        let type_id = match kind {
            AllocKind::Object(id) => id.0 as i32,
            AllocKind::Array { header_bytes } => {
                // The header width is part of the array ABI contract; it is
                // applied at the alloc/free call sites (not here — `newbf_alloc`
                // is shape-agnostic and returns the base). Bind it so the field
                // is read (documenting the contract) without altering behavior.
                let _ = header_bytes;
                -1
            }
            AllocKind::Raw => -1,
        };
        // MS-T7: record a named site and pass its table index as `site_id`. The
        // index is module-global (the table is borrowed from the `Module`), so two
        // allocations in different functions get distinct ids. With no site (a
        // synthesized alloc) keep the `0` placeholder and record nothing — the
        // guard still faults/aborts, just without a resolved name.
        let site_id = match site {
            Some((sp, src)) => {
                let id = self.alloc_sites.len() as i32;
                self.alloc_sites.push(AllocSite {
                    function: self.fb.name().to_string(),
                    file: self.file_name.clone(),
                    line: line_of(src, sp),
                });
                id
            }
            None => 0,
        };
        self.fb.call(
            "newbf_alloc",
            vec![
                size,
                Value::int(type_id as i128, IrType::I32),
                Value::int(site_id as i128, IrType::I32),
            ],
            ret_ty,
        )
    }

    /// Allocate a length-prefixed array block of `count` elements of type `elem`:
    /// `newbf_alloc(8 + count·sizeof(elem))`, store the length in the first 8
    /// bytes, and yield a pointer to the *elements* (8 bytes past the block). So
    /// `a[i]` is an ordinary typed-pointer index and `a.Count` reads `ptr[-1]`.
    fn alloc_array(&mut self, count: Value, elem: IrType, site: Option<(Span, &str)>) -> Value {
        let esz = self.size_of_ty(elem);
        let bytes = self.fb.bin(IrBin::Mul, count.clone(), esz, IrType::I64);
        let total = self
            .fb
            .bin(IrBin::Add, bytes, Value::int(8, IrType::I64), IrType::I64);
        let block = self.heap_alloc(total, AllocKind::Array { header_bytes: 8 }, IrType::Ptr, site);
        self.fb.store(block.clone(), count);
        self.fb
            .elem_addr(block, IrType::U8, Value::int(8, IrType::I64))
    }

    /// Build the argument list for a `params T[]` call: coerce the fixed leading
    /// args to their param types, then pack every remaining arg into a fresh
    /// `T[]`. `formal` is the callee's parameter types *without* `this`; its last
    /// entry is the `T[]` slot. The result excludes `this` (the caller prepends it
    /// for an instance method).
    fn pack_variadic_args(
        &mut self,
        formal: &[IrType],
        elem: IrType,
        arg_vals: Vec<(Value, IrType)>,
    ) -> Vec<Value> {
        let fixed = formal.len().saturating_sub(1);
        let mut out: Vec<Value> = Vec::with_capacity(formal.len());
        let mut it = arg_vals.into_iter();
        for ft in formal.iter().take(fixed) {
            if let Some((v, t)) = it.next() {
                out.push(self.coerce(v, t, *ft));
            }
        }
        let rest: Vec<(Value, IrType)> = it.collect();
        // MS-T7: a `params T[]` pack is compiler-synthesized (no user `new`), so
        // it carries no named site.
        let arr = self.alloc_array(Value::int(rest.len() as i128, IrType::I64), elem, None);
        let fmt_arg = matches!(elem, IrType::Struct(id) if self.structs.prefixes[id.0 as usize] == "FormatArg.");
        for (i, (v, t)) in rest.into_iter().enumerate() {
            let cv = if fmt_arg { self.make_format_arg(v, t, elem) } else { self.coerce(v, t, elem) };
            let ep = self
                .fb
                .elem_addr(arr.clone(), elem, Value::int(i as i128, IrType::I64));
            self.fb.store(ep, cv);
        }
        out.push(arr);
        out
    }

    /// N7: wrap one `params FormatArg[]` argument (the corlib's formatting
    /// variant, `String.AppendF` / `Console.WriteLine(fmt, …)`): a number,
    /// bool or char keeps its value and kind; a `String` is passed by
    /// reference; any other class or struct is rendered NOW through its own
    /// `ToString(String)` (virtual when it has a slot) — or its type name when
    /// it has none — into a fresh `String` the formatter deletes (`mOwned`).
    /// `char8` and `uint8` are one IR type, so an 8-bit unsigned value
    /// formats as a character.
    fn make_format_arg(&mut self, v: Value, t: IrType, elem: IrType) -> Value {
        let IrType::Struct(fid) = elem else { return undef(elem) };
        let string_id = self.structs.by_name.get("String").copied();
        let slot = self.fb.alloca(elem);
        let set = |lw: &mut Self, name: &str, val: Value| {
            if let Some(i) = lw.structs.defs[fid.0 as usize].fields.iter().position(|f| f.name == name) {
                let a = lw.fb.field_addr(slot.clone(), fid, i as u32);
                lw.fb.store(a, val);
            }
        };
        set(self, "mInt", Value::int(0, IrType::I64));
        set(self, "mFloat", Value::float(0.0, IrType::F64));
        set(self, "mStr", Value::Const(Const::Null));
        set(self, "mCStr", Value::Const(Const::Null));
        set(self, "mOwned", Value::bool(false));
        let kind = |k: i128| Value::int(k, IrType::I32);
        match t {
            IrType::Int { bits: 8, signed: false } => {
                set(self, "mKind", kind(4));
                let w = self.coerce(v, t, IrType::I64);
                set(self, "mInt", w);
            }
            IrType::Int { bits, signed } => {
                set(self, "mKind", kind(if signed { 0 } else { 1 }));
                set(self, "mBits", Value::int(bits as i128, IrType::I32));
                let w = self.coerce(v, t, IrType::I64);
                set(self, "mInt", w);
            }
            IrType::Float { bits } => {
                set(self, "mKind", kind(2));
                set(self, "mBits", Value::int(bits as i128, IrType::I32));
                let w = self.coerce(v, t, IrType::F64);
                set(self, "mFloat", w);
            }
            IrType::Bool => {
                set(self, "mKind", kind(3));
                let w = self.coerce(v, t, IrType::I64);
                set(self, "mInt", w);
            }
            IrType::Ref(id) if Some(id) == string_id => {
                set(self, "mKind", kind(5));
                set(self, "mStr", v);
            }
            IrType::Ref(id) | IrType::Struct(id) if string_id.is_some() => {
                let sid = string_id.unwrap();
                let out = self.construct_string(Value::str(String::new()));
                let sig = self.structs.methods[id.0 as usize]
                    .get("ToString")
                    .and_then(|c| pick_overload(c, &[IrType::Ref(sid)], true))
                    .filter(|m| m.is_instance)
                    .cloned();
                match sig {
                    Some(sig) => {
                        let recv = if let IrType::Struct(_) = t {
                            let tmp = self.fb.alloca(t);
                            self.fb.store(tmp.clone(), v);
                            tmp
                        } else {
                            v
                        };
                        let args = vec![recv.clone(), out.clone()];
                        if matches!(t, IrType::Ref(_))
                            && let Some(&vs) = self.structs.vslots[id.0 as usize].get("ToString")
                        {
                            let vtbl = self.load_vtable_base(recv);
                            let sp = self.fb.elem_addr(vtbl, IrType::Ptr, Value::int(vs as i128, IrType::I64));
                            let fnptr = self.fb.load(sp, IrType::Ptr);
                            self.fb.call_indirect(fnptr, args, IrType::Void);
                        } else {
                            self.fb.call(sig.full_name, args, IrType::Void);
                        }
                    }
                    None => {
                        let name = self.structs.prefixes[id.0 as usize].trim_end_matches('.').to_string();
                        if let Some(app) = self.structs.methods[sid.0 as usize]
                            .get("Append")
                            .and_then(|c| pick_overload(c, &[IrType::Ptr], true))
                            .cloned()
                        {
                            self.fb.call(app.full_name, vec![out.clone(), Value::str(name)], IrType::Void);
                        }
                    }
                }
                set(self, "mKind", kind(5));
                set(self, "mStr", out);
                set(self, "mOwned", Value::bool(true));
            }
            // A string literal (`char8*`, NUL-terminated).
            IrType::Ptr => {
                set(self, "mKind", kind(7));
                set(self, "mCStr", v);
            }
            _ => {
                set(self, "mKind", kind(6));
            }
        }
        self.fb.load(slot, elem)
    }

    /// `new T[n]` → an `n`-element heap array (elements indeterminate).
    fn lower_array_new(&mut self, elem: IrType, len: &Expr, src: &str) -> (Value, IrType) {
        let (lv, lt) = self.expr(len, src);
        let n = self.coerce(lv, lt, IrType::I64);
        // MS-T7: a user-written `new T[n]` — name the site at the length expr.
        (self.alloc_array(n, elem, Some((len.span(), src))), IrType::Ptr)
    }

    /// N12: allocate a multi-dimensional array: the usual 8-byte count header
    /// (the total element count, so `delete` frees `ptr - 8` as for any
    /// array), the elements row-major, then one i64 per dimension after the
    /// last element. Yields the element pointer.
    fn alloc_array_md(&mut self, dims: &[Value], elem: IrType, site: Option<(Span, &str)>) -> Value {
        let mut total = Value::int(1, IrType::I64);
        for d in dims {
            total = self.fb.bin(IrBin::Mul, total, d.clone(), IrType::I64);
        }
        let esz = self.size_of_ty(elem);
        let bytes = self.fb.bin(IrBin::Mul, total.clone(), esz, IrType::I64);
        let extra = Value::int(8 + 8 * dims.len() as i128, IrType::I64);
        let size = self.fb.bin(IrBin::Add, bytes.clone(), extra, IrType::I64);
        let block = self.heap_alloc(size, AllocKind::Array { header_bytes: 8 }, IrType::Ptr, site);
        self.fb.store(block.clone(), total);
        let elems = self.fb.elem_addr(block, IrType::U8, Value::int(8, IrType::I64));
        let end = self.fb.elem_addr(elems.clone(), IrType::U8, bytes);
        for (i, d) in dims.iter().enumerate() {
            let a = self.fb.elem_addr(end.clone(), IrType::I64, Value::int(i as i128, IrType::I64));
            self.fb.store(a, d.clone());
        }
        elems
    }

    /// N12: the address of dimension `d`'s length of a multi-dimensional
    /// array (stored after the elements).
    fn md_dim_addr(&mut self, arr: Value, elem: IrType, d: Value) -> Value {
        let hdr = self.fb.elem_addr(arr.clone(), IrType::U8, Value::int(-8, IrType::I64));
        let total = self.fb.load(hdr, IrType::I64);
        let esz = self.size_of_ty(elem);
        let bytes = self.fb.bin(IrBin::Mul, total, esz, IrType::I64);
        let end = self.fb.elem_addr(arr, IrType::U8, bytes);
        self.fb.elem_addr(end, IrType::I64, d)
    }

    /// N12: `new T[a, b, …]` (elements zeroed by the allocator's contract as
    /// for `new T[n]`).
    fn lower_array_new_md(&mut self, elem: IrType, lens: &[Expr], src: &str) -> (Value, IrType) {
        let mut dims = Vec::new();
        for l in lens {
            let (v, t) = self.expr(l, src);
            dims.push(self.coerce(v, t, IrType::I64));
        }
        (self.alloc_array_md(&dims, elem, Some((lens[0].span(), src))), IrType::Ptr)
    }

    /// N12: `new T[,]((a, b), (c, d))` — nested tuples give the dimensions
    /// (from the first entry at each level) and the elements, row-major.
    fn lower_array_init_md(&mut self, elem: IrType, rank: usize, values: &[Expr], sp: Span, src: &str) -> (Value, IrType) {
        fn items(e: &Expr) -> Option<&[Expr]> {
            match e {
                Expr::Tuple { elems, .. } => Some(elems),
                Expr::Paren { inner, .. } => Some(std::slice::from_ref(&**inner)),
                _ => None,
            }
        }
        let mut dims = vec![values.len()];
        let mut level: Vec<&Expr> = values.iter().collect();
        for _ in 1..rank {
            let Some(first) = level.first().and_then(|e| items(e)) else {
                self.diag_at(sp, src, "a multi-dimensional array initializer needs one nested `( … )` per dimension");
                return (zero_of(IrType::Ptr), IrType::Ptr);
            };
            let n = first.len();
            let mut next = Vec::new();
            for e in &level {
                match items(e) {
                    Some(xs) if xs.len() == n => next.extend(xs.iter()),
                    _ => {
                        self.diag_at(e.span(), src, "the rows of a multi-dimensional array initializer differ in length");
                        return (zero_of(IrType::Ptr), IrType::Ptr);
                    }
                }
            }
            dims.push(n);
            level = next;
        }
        let dvals: Vec<Value> = dims.iter().map(|&d| Value::int(d as i128, IrType::I64)).collect();
        let arr = self.alloc_array_md(&dvals, elem, Some((sp, src)));
        for (i, val) in level.into_iter().enumerate() {
            let (v, vt) = self.lower_arg_targeted(elem, val, src).unwrap_or_else(|| self.expr(val, src));
            let cv = self.coerce(v, vt, elem);
            let ep = self.fb.elem_addr(arr.clone(), elem, Value::int(i as i128, IrType::I64));
            self.fb.store(ep, cv);
        }
        (arr, IrType::Ptr)
    }

    /// `new T[](v0, v1, …)` / `new T[N](v0, …)` — an array initializer. The count
    /// is the explicit size if present, else the number of values; each value is
    /// stored into its element slot (coerced to `T`). Slots past the value list
    /// (when `N` exceeds the value count) are left indeterminate.
    fn lower_array_new_init(
        &mut self,
        elem: IrType,
        size: Option<&Expr>,
        values: &[Expr],
        src: &str,
    ) -> (Value, IrType) {
        let count = match size {
            Some(e) => {
                let (v, t) = self.expr(e, src);
                self.coerce(v, t, IrType::I64)
            }
            None => Value::int(values.len() as i128, IrType::I64),
        };
        // MS-T7: user-written `new T[](…)` / `new T[N](…)` — name the site at the
        // size expr if present, else the first element value (best-effort source
        // location for the allocation).
        let site = size
            .map(|e| e.span())
            .or_else(|| values.first().map(|e| e.span()))
            .map(|sp| (sp, src));
        let elems = self.alloc_array(count, elem, site);
        for (i, val) in values.iter().enumerate() {
            // N13: an element is target-typed by the element type (`.()`).
            let (v, vt) = self.lower_arg_targeted(elem, val, src).unwrap_or_else(|| self.expr(val, src));
            let cv = self.coerce(v, vt, elem);
            let ep = self
                .fb
                .elem_addr(elems.clone(), elem, Value::int(i as i128, IrType::I64));
            self.fb.store(ep, cv);
        }
        (elems, IrType::Ptr)
    }

    /// CB-T3 / CR-T0: inside a `[Comptime, EmitGenerator]` body, rewrite a
    /// `Compiler.EmitTypeBody(text)` call into the host emit shim
    /// `__newbf_ct_emit(<owner-id literal>, text.Ptr, text.Len)`
    /// (comptime-breadth §3.3 / comptime-reflection §3.2) so that when CB-T4
    /// JIT-runs the generator, the emitted text lands in `EMIT_SINK` keyed by the
    /// owner.
    ///
    /// Returns `None` (no rewrite — the call lowers normally) unless **all** of:
    ///   * `self.emit_owner` is `Some(owner_id)` (we're in an emit generator);
    ///   * the receiver `base` is exactly `Compiler` and `name == "EmitTypeBody"`;
    ///   * there is exactly one argument.
    ///
    /// Once we are committed (an emit generator calling `Compiler.EmitTypeBody`
    /// with one arg), the **text argument** is accepted in exactly two shapes —
    /// and **anything else is a loud diagnostic, never a silent decline** (R4):
    ///   * a **string literal** (CB-T3's v1 fast path) — decided from the AST
    ///     *before* any emission, so the literal lowering is byte-identical to
    ///     before (behavior-preserving);
    ///   * a runtime **`Ref(String)`** value (CR-T0) — lowered **exactly once**,
    ///     then its byte pointer (`Ptr()` → `char8*`) and length (`Length()` →
    ///     `int` = i64, narrowed to i32 via [`Self::coerce`]) are read **through
    ///     the methods table** (the `append_to_string` pattern, never a raw
    ///     `field_addr`: `String` is a class whose field 0 is the `%ClassVData`
    ///     header, so a direct char-pointer field read would be off-by-one).
    ///
    /// **Why a diagnostic and not `return None` for the non-literal/non-`String`
    /// case (R4).** The caller (`Expr::Call` → `Expr::Member`) falls through on
    /// `None` to `lower_method_call`, which **re-lowers** the arg — so (a) a
    /// side-effecting arg already lowered here would be emitted *twice* (a leaked
    /// `new String` copy), and (b) a non-`String` arg would resolve against the
    /// empty `[Comptime] Compiler.EmitTypeBody(String)` stub and the emission
    /// would be **silently dropped**. So once we have lowered the arg we **never**
    /// `return None`: a `Ref(String)` is consumed; anything else emits the
    /// recognizable `void __newbf_ct_emit_error(i32 owner, char8* msg, i32 len)`
    /// marker (a sibling of the emit shim — see `newbf-comptime`'s sandbox
    /// binding, which surfaces it into `EmitOutcome.diagnostics`) and recovers.
    /// `lower_program` has no diagnostic sink (comptime-breadth invariant), so the
    /// marker — not a `Diagnostic` push — is how the seam stays loud.
    ///
    /// The emitted (success) call's signature is EXACTLY `void __newbf_ct_emit(i32,
    /// ptr, i32)` — matching `newbf_comptime::__newbf_ct_emit(i32 owner_type_id,
    /// *const u8 ptr, i32 len)`. The owner-id literal is the owner's dense
    /// `StructId` (the per-round id CB-T4 resolves back to the qual-name). For a
    /// literal, `text.Ptr` is the string literal's `char8*` (a `Const::Str`, the
    /// same construct ordinary string literals lower to) and `text.Len` is its
    /// decoded byte length as an `i32`. The LLVM backend `get_or_declare`s the
    /// shim from the call's argument types, so the IR/LLVM is well-formed.
    fn try_lower_emit_type_body(
        &mut self,
        base: &Expr,
        name: &str,
        args: &[Expr],
        src: &str,
    ) -> Option<(Value, IrType)> {
        let owner_id = self.emit_owner?;
        if name != "EmitTypeBody" {
            return None;
        }
        // Receiver must be the bare `Compiler` static class.
        let Expr::Ident(b) = base else { return None };
        if b.text(src) != "Compiler" {
            return None;
        }
        // Exactly one text argument; otherwise decline EARLY (before any
        // emission) — an arity mismatch is the ordinary unresolved-call path's
        // job, not ours, and declining here is safe precisely because nothing
        // has been lowered yet.
        let [arg] = args else { return None };

        // Fast path (back-compat): a string LITERAL stays a static `.rodata`
        // `Const::Str` + a compile-time `text.len()` constant. The branch is
        // decided from the AST *before* any emission, so no double-evaluation is
        // possible and this lowering is byte-identical to CB-T3 (behavior-
        // preserving — the entire run-corpus literal path is untouched).
        if let Expr::Str(s) = arg {
            let text = decode_string_literal(s.text(src));
            let len = text.len() as i128;
            let ptr = Value::str(text);
            // void __newbf_ct_emit(i32 owner, char8* ptr, i32 len)
            self.fb.call(
                "__newbf_ct_emit",
                vec![
                    Value::int(owner_id.0 as i128, IrType::I32),
                    ptr,
                    Value::int(len, IrType::I32),
                ],
                IrType::Void,
            );
            // `EmitTypeBody` is `void`; an expression-statement use discards this.
            return Some((Value::int(0, IrType::I32), IrType::Void));
        }

        // CR-T0: any expression that lowers to `Ref(String)`. Lower it EXACTLY
        // ONCE — `Ptr()`/`Length()` are then emitted as direct `fb.call`s on the
        // already-lowered `Value`, never by re-passing the `Expr` through
        // `lower_method_call` (which would re-lower the receiver → the double-eval
        // hazard R4 flags).
        let (sval, sty) = self.expr(arg, src);
        let string_id = self.structs.by_name.get("String").copied();

        if let Some(string_id) = string_id
            && sty == IrType::Ref(string_id)
        {
            // Read `text.Ptr()` (→ `char8*`) and `text.Length()` (→ `int` = i64)
            // through the methods table (the `append_to_string` pattern at
            // `lower.rs:10134`), NOT `field_addr` — `String` is a class whose
            // field 0 is the `%ClassVData` header, so reading `mPtr`/`mLength` by
            // index is off-by-one and layout-fragile. Both are instance methods
            // with only the leading `this` (`params.len() == 1`, no explicit
            // params), matching the `String.bf` `Ptr()`/`Length()` signatures.
            let ptr_sig = self.structs.methods[string_id.0 as usize]
                .get("Ptr")
                .and_then(|cands| {
                    cands
                        .iter()
                        .find(|m| m.is_instance && m.params.len() == 1)
                })
                .cloned();
            let len_sig = self.structs.methods[string_id.0 as usize]
                .get("Length")
                .and_then(|cands| {
                    cands
                        .iter()
                        .find(|m| m.is_instance && m.params.len() == 1)
                })
                .cloned();

            // Corlib is linked whenever a `Ref(String)` reaches here, so both
            // sigs are present. If a future change ever removes one, fall back to
            // the SAME loud diagnostic (below) rather than panic — never a silent
            // miscompile.
            if let (Some(ptr_sig), Some(len_sig)) = (ptr_sig, len_sig) {
                let ptr = self
                    .fb
                    .call(ptr_sig.full_name, vec![sval.clone()], ptr_sig.ret);
                let len64 = self.fb.call(len_sig.full_name, vec![sval], len_sig.ret);
                // The shim wants `i32`; `Length()` is `int` (i64). Narrow via
                // `coerce` (its int→int arm picks `CastKind::Trunc` by width) —
                // there is no `fb.trunc`.
                let len = self.coerce(len64, len_sig.ret, IrType::I32);
                self.fb.call(
                    "__newbf_ct_emit",
                    vec![Value::int(owner_id.0 as i128, IrType::I32), ptr, len],
                    IrType::Void,
                );
                return Some((Value::int(0, IrType::I32), IrType::Void));
            }
        }

        // Neither a string literal nor a `Ref(String)`: a real user error. The
        // arg has already been lowered ONCE (above) — we MUST NOT `return None`
        // (that re-lowers it in the fall-through → double-emit) and MUST NOT let
        // it resolve against the empty `Compiler.EmitTypeBody(String)` stub (the
        // emission would vanish). Emit the loud `__newbf_ct_emit_error` marker
        // carrying the diagnostic text, then recover with the `void` result.
        self.emit_ct_emit_error(
            owner_id,
            "Compiler.EmitTypeBody expects a string literal or a String",
        );
        Some((Value::int(0, IrType::I32), IrType::Void))
    }

    /// CR-T0: emit the `void __newbf_ct_emit_error(i32 owner, char8* msg, i32
    /// len)` diagnostic marker — a sibling of `__newbf_ct_emit` carrying a
    /// human-readable message. `lower_program` has no diagnostic sink
    /// (comptime-breadth invariant), so a bad `Compiler.EmitTypeBody` argument is
    /// surfaced this way: the marker is recognizable in the lowered IR (a sema
    /// unit test asserts it, and that no `EmitTypeBody` call remains), and the
    /// `newbf-comptime` sandbox binds it so that if the generator actually runs
    /// the message reaches `EmitOutcome.diagnostics`. Never silent, never a panic.
    fn emit_ct_emit_error(&mut self, owner_id: StructId, msg: &str) {
        let len = msg.len() as i128;
        let ptr = Value::str(msg.to_string());
        self.fb.call(
            "__newbf_ct_emit_error",
            vec![
                Value::int(owner_id.0 as i128, IrType::I32),
                ptr,
                Value::int(len, IrType::I32),
            ],
            IrType::Void,
        );
    }

    /// N8: whether `e` is a heap array (`T[]`) — an array local/param, or a
    /// `T[]` field reached through `this` or a class-typed local.
    fn is_array_expr(&self, e: &Expr, src: &str) -> bool {
        match e {
            Expr::Ident(s) => {
                self.array_locals.contains(s.text(src))
                    || (self.lookup(s.text(src)).is_none()
                        && matches!(self.bare_member(s.text(src)),
                            Some(BareName::Static(sym, _)) if self.structs.static_arrays.contains(&sym)))
            }
            Expr::Member { base, name, .. } => {
                if let Some(p) = dotted_path(base, src)
                    && self.lookup(p.split('.').next().unwrap_or("")).is_none()
                    && self.structs.static_arrays.contains(&format!("{p}.{}", name.text(src)))
                {
                    return true;
                }
                let owner = match &**base {
                    Expr::This(_) => self.cur_type,
                    Expr::Ident(b) => match self.lookup(b.text(src)) {
                        Some((_, IrType::Ref(id))) => Some(id),
                        _ => None,
                    },
                    _ => None,
                };
                // N9: an inherited `T[]` field counts too (walk the bases).
                let mut cur = owner;
                while let Some(id) = cur {
                    let n = &self.structs.defs[id.0 as usize].name;
                    let simple = n.rsplit('.').next().unwrap_or(n);
                    match self.structs.array_fields.get(&format!("{simple}.{}", name.text(src))) {
                        Some(v) => return *v,
                        None => cur = self.structs.bases[id.0 as usize],
                    }
                }
                false
            }
            _ => false,
        }
    }

    /// N12: `e.M(…)` on a plain enum value (`mut` methods get its address)
    /// and `Enum.M(…)` for a static one.
    fn try_enum_method_call(&mut self, base: &Expr, mname: &str, args: &[Expr], src: &str) -> Option<(Value, IrType)> {
        if self.structs.enum_methods.is_empty() {
            return None;
        }
        let (en, is_type) = match strip_parens(base) {
            Expr::Ident(b) if self.lookup(b.text(src)).is_none() && self.structs.enum_methods.contains_key(b.text(src)) => {
                (b.text(src).to_string(), true)
            }
            _ => (self.enum_of_expr(base, src)?, false),
        };
        let cands: Vec<EnumMethod> = self
            .structs
            .enum_methods
            .get(&en)?
            .iter()
            .filter(|m| m.name == mname && m.params.len() == args.len() && m.is_static == is_type)
            .cloned()
            .collect();
        let em = cands.first()?.clone();
        let mut call_args = Vec::new();
        if !em.is_static {
            if em.is_mut {
                let addr = match self.lvalue(base, src) {
                    Some((a, _)) => a,
                    None => {
                        let (v, t) = self.expr(base, src);
                        let slot = self.fb.alloca(I32);
                        let v = self.coerce(v, t, I32);
                        self.fb.store(slot.clone(), v);
                        slot
                    }
                };
                call_args.push(addr);
            } else {
                let (v, t) = self.expr_enum_hinted(base, Some(&en), src);
                call_args.push(self.coerce(v, t, I32));
            }
        }
        for (a, pt) in args.iter().zip(&em.params) {
            let (v, t) = self.lower_arg_targeted(*pt, a, src).unwrap_or_else(|| self.expr(a, src));
            call_args.push(self.coerce(v, t, *pt));
        }
        Some((self.fb.call(em.sym, call_args, em.ret), em.ret))
    }

    /// `a.Count` / `a.Length` for a heap-array local → load the length header
    /// stored at `elements_ptr - 8`. `None` unless `base` is a known array local
    /// and `name` is `Count`/`Length`.
    fn try_array_count(&mut self, base: &Expr, name: &str, src: &str) -> Option<(Value, IrType)> {
        if !matches!(name, "Count" | "Length") {
            return None;
        }
        // N11: a fixed-size array's length is its `N`.
        if let Some(id) = self.expr_struct_id(base, src)
            && let Some(&(_, n)) = self.structs.sized_info.get(&id)
        {
            return Some((Value::int(n as i128, IrType::I64), IrType::I64));
        }
        if !self.is_array_expr(base, src) {
            return None;
        }
        let (ptr, _) = self.expr(base, src);
        let hdr = self
            .fb
            .elem_addr(ptr, IrType::U8, Value::int(-8, IrType::I64));
        Some((self.fb.load(hdr, IrType::I64), IrType::I64))
    }

    /// N12: `new S(…)` / `scope S(…)` of a value struct is an `S*`: the
    /// constructed value stored in a fresh heap block (freed by `delete`) or
    /// stack slot. `None` when the operand does not name a value struct.
    fn value_struct_alloc(&mut self, operand: &Expr, scope: bool, src: &str) -> Option<(Value, IrType)> {
        if !matches!(operand, Expr::Call { .. }) || generic_new_parts(operand, src).is_some() {
            return None;
        }
        let name = ctor_class_name(operand, src)?;
        if self.lookup(name).is_some() {
            return None;
        }
        let Some(IrType::Struct(id)) = self.structs.ty_of(name) else { return None };
        if id == self.structs.func_struct
            || self.structs.sized_info.contains_key(&id)
            || !matches!(self.structs.kinds[id.0 as usize], StructKind::Value)
        {
            return None;
        }
        let sty = IrType::Struct(id);
        let (v, t) = self.expr(operand, src);
        let v = self.coerce(v, t, sty);
        let p = if scope {
            self.fb.alloca(sty)
        } else {
            let size = self.size_of_ty(sty);
            self.heap_alloc(size, AllocKind::Raw, IrType::Ptr, Some((operand.span(), src)))
        };
        self.fb.store(p.clone(), v);
        // N13: `scope S()` runs S's destructor when its scope ends.
        if scope
            && self.value_struct_needs_dtor(id)
            && let Some((_, frame)) = self.scope_allocs.last_mut()
        {
            frame.push(ScopeAlloc::StructDtor { addr: p.clone(), id });
        }
        self.last_addr_elem = Some(sty);
        Some((p, IrType::Ptr))
    }

    fn lower_new(&mut self, operand: &Expr, src: &str) -> (Value, IrType) {
        // Object initializer `new T(args) { field = value, … }`: the operand is an
        // `Initializer` wrapping the construction. Allocate + run the ctor on the
        // inner base, then store each field through the new reference.
        if let Expr::Initializer { base, entries, .. } = operand {
            // Array collection init `new T[N] { v0, v1, … }`: the entries are the
            // element values, so build the array directly (the size from `[N]`, or
            // the entry count).
            if let Expr::Index {
                base: ibase,
                args: sz,
                ..
            } = &**base
                && let Some(elem) = self.array_elem_ty(ibase, src)
            {
                return self.lower_array_new_init(elem, sz.first(), entries, src);
            }
            let (obj, t) = self.lower_new(base, src);
            if let IrType::Ref(id) = t {
                self.assign_init_fields(obj.clone(), id, entries, src);
            }
            return (obj, t);
        }
        // Array allocation `new T[n]`: the operand is an `Index` whose base names
        // the element type. (A user-indexer `new` would have a *value* base, not a
        // type name, so `array_elem_ty` returning `Some` discriminates.)
        if let Expr::Index { base, args, .. } = operand
            && let Some(len) = args.first()
            && let Some(elem) = self.array_elem_ty(base, src)
        {
            if args.len() > 1 {
                return self.lower_array_new_md(elem, args, src);
            }
            return self.lower_array_new(elem, len, src);
        }
        // Array initializer `new T[](v0, …)` / `new T[N](v0, …)`: a `Call` whose
        // callee is the `T[size?]` index shape; the call args are the elements.
        if let Expr::Call {
            callee,
            args: values,
            ..
        } = operand
            && let Expr::Index { base, args: sz, span: isp } = &**callee
            && let Some(elem) = self.array_elem_ty(base, src)
        {
            // N12: `new T[,](( … ), ( … ))` — rank from the commas.
            // (The parser keeps a bare `,` of `[,]` as a name.)
            let empty_dims = sz.iter().all(|a| matches!(a, Expr::Ident(t) if t.text(src).trim() == ","));
            let rank = if empty_dims {
                let text = isp.text(src);
                let tail = &text[text.rfind('[').unwrap_or(0)..];
                tail.matches(',').count() + 1
            } else {
                sz.len()
            };
            if rank > 1 {
                return self.lower_array_init_md(elem, rank, values, operand.span(), src);
            }
            return self.lower_array_new_init(elem, sz.first(), values, src);
        }
        let dot_target = if is_dot_new_operand(operand, src) { self.new_target.take() } else { None };
        // N12: `new .(v0, …)` where an array is expected (a typed local or
        // the return type): an array initializer.
        if dot_target.is_none()
            && let Expr::Call { callee, args: values, .. } = operand
            && matches!(&**callee, Expr::DotIdent { name, .. } if name.text(src) == ".")
            && let Some(elem) = self.arr_target.or(self.ret_arr_elem)
        {
            return self.lower_array_new_init(elem, None, values, src);
        }
        if let Some(id) = dot_target.or_else(|| self.new_class_id(operand, src)) {
            let size = self.fb.size_of(id);
            // MS-T7: a user-written `new T(…)` — name the site at the `new`
            // operand's span (the enclosing function comes from `self.fb`).
            let p = self.heap_alloc(
                size,
                AllocKind::Object(id),
                IrType::Ref(id),
                Some((operand.span(), src)),
            );
            // Object header (ClassVData*) at offset 0. RF-T2: ALWAYS store
            // `&classvdata_name(id)` — every `StructKind::Ref` now has a
            // ClassVData global (entries empty when vimpls empty), so the header
            // is never null. This is what `is`/`as` compares against and what
            // `GetType()` (RF-T5) reads the type-id through.
            let hdr = self.fb.field_addr(p.clone(), id, 0);
            let header = self
                .fb
                .global_addr(classvdata_name(&self.structs.prefixes[id.0 as usize]));
            self.fb.store(hdr, header);
            // Apply constant field defaults (`int32 v = 9;`) for this class and its
            // bases before any constructor runs, so a ctor body can override them.
            self.emit_field_inits(p.clone(), id);
            // Implicitly chain the parameterless base constructors, root-first, so
            // inherited fields are initialized before this class's own ctor runs.
            // (Explicit `: base(args)` chaining isn't parsed yet, so every ctor is
            // implicit — this is the whole chain.)
            let mut chain: Vec<StructId> = Vec::new();
            let mut bid = self.structs.bases[id.0 as usize];
            while let Some(b) = bid {
                chain.push(b);
                bid = self.structs.bases[b.0 as usize];
            }
            for &b in chain.iter().rev() {
                if let Some(ctor) = self.structs.ctor_for(b, 0) {
                    self.fb.call(ctor.full_name, vec![p.clone()], IrType::Void);
                }
            }
            // Run the constructor matching the args; coercion makes each arg its
            // declared param type. TA-5 fork (§3.7, mirrors the TA-3
            // `lower_method_call` fork): the hot path is "no pending args" — a
            // single O(args) syntactic scan gates the two-phase machinery. With no
            // target-typed dot-form arg the EXISTING arity-only `ctor_for` + eager
            // loop runs verbatim (byte-identical to pre-TA-5). When any arg is a
            // pending dot-form, resolve the ctor with the shape gate
            // (`ctor_for_partial`) and emit the final args via `finish_args` against
            // the resolved ctor's params past the leading `this` — pending slots
            // lowered NOW against their formal param type. Exactly one Phase-1 +
            // one `finish_args`, all in the current block (the values dominate the
            // single terminal ctor `call`), so each pending arg is constructed once.
            let args = ctor_args(operand);
            if args.iter().any(|a| arg_is_pending(a, src)) {
                let (partial, shapes) = self.lower_args_phase1(args, src);
                if let Some(ctor) = self.structs.ctor_for_partial(id, &shapes) {
                    // Formal params exclude the leading `this` (the ctor's own
                    // receiver, prepended below). Ctors are not variadic.
                    let formal: Vec<IrType> = ctor.params[1..].to_vec();
                    let mut call_args = vec![p.clone()];
                    call_args.extend(self.finish_args(&formal, None, partial, args, src, &ctor.defaults.clone()));
                    self.fb.call(ctor.full_name, call_args, IrType::Void);
                }
            } else if self.structs.ctor_for(id, args.len()).is_some() {
                // N9: lower the arguments, then pick the same-arity ctor whose
                // parameter types fit them best.
                let vals: Vec<(Value, IrType)> = args.iter().map(|a| self.expr(a, src)).collect();
                let tys: Vec<IrType> = vals.iter().map(|(_, t)| *t).collect();
                let ctor = self.structs.ctor_for_tys(id, &tys).expect("an arity match exists");
                let mut call_args = vec![p.clone()];
                for (i, (v, t)) in vals.into_iter().enumerate() {
                    let pt = ctor.params.get(i + 1).copied().unwrap_or(t);
                    call_args.push(self.coerce(v, t, pt));
                }
                self.fb.call(ctor.full_name, call_args, IrType::Void);
            }
            return (p, IrType::Ref(id));
        }
        (undef(IrType::Ptr), IrType::Ptr)
    }

    /// Construct a corlib `String` from a C-string pointer (the target-typed
    /// literal path): `malloc` the body, zero the header, run `String(char8*)`.
    fn construct_string(&mut self, cstr: Value) -> Value {
        let Some(id) = self.structs.by_name.get("String").copied() else {
            return cstr;
        };
        let size = self.fb.size_of(id);
        // MS-T7: a target-typed String literal is compiler-synthesized sugar (not
        // a user `new`), so it carries no named site (memory-safety.md §B1).
        let p = self.heap_alloc(size, AllocKind::Object(id), IrType::Ref(id), None);
        // RF-T2: store the ClassVData header (String is a `StructKind::Ref`, so
        // it has a `classvdata_name` global), never null.
        let hdr = self.fb.field_addr(p.clone(), id, 0);
        let header = self
            .fb
            .global_addr(classvdata_name(&self.structs.prefixes[id.0 as usize]));
        self.fb.store(hdr, header);
        if let Some(ctor) = self.structs.ctor_for(id, 1) {
            self.fb
                .call(ctor.full_name, vec![p.clone(), cstr], IrType::Void);
        }
        p
    }

    /// Lower an interpolated string `$"…{expr}…"` to a freshly-allocated
    /// `String`: `new String()`, then append each literal run (byte-by-byte) and
    /// each hole's value through the type-matched `String.Append` overload —
    /// `Append(String)` for a `String`, `Append(char8)` for a `char8`,
    /// `Append(int)` for any integer (widened to `int`). Other hole types are
    /// evaluated for effect and skipped (no `Append` overload yet). The result is
    /// a `String` reference the caller owns (must `delete`), like a target-typed
    /// string literal.
    fn lower_interp(&mut self, parts: &[InterpPart], src: &str) -> (Value, IrType) {
        let Some(id) = self.structs.by_name.get("String").copied() else {
            return (undef(IrType::Ptr), IrType::Ptr);
        };
        // new String(): newbf_alloc the body, store the ClassVData header
        // (RF-T2: never null — String is a `StructKind::Ref`), run the 0-arg ctor.
        let size = self.fb.size_of(id);
        // MS-T7: interpolated-string sugar is compiler-synthesized (not a user
        // `new`), so it carries no named site (memory-safety.md §B1).
        let s = self.heap_alloc(size, AllocKind::Object(id), IrType::Ref(id), None);
        let hdr = self.fb.field_addr(s.clone(), id, 0);
        let header = self
            .fb
            .global_addr(classvdata_name(&self.structs.prefixes[id.0 as usize]));
        self.fb.store(hdr, header);
        if let Some(ctor) = self.structs.ctor_for(id, 0) {
            self.fb.call(ctor.full_name, vec![s.clone()], IrType::Void);
        }

        for part in parts {
            match part {
                InterpPart::Lit(text) => {
                    // Append each UTF-8 byte as a char8 (the corlib String is
                    // byte-based), so multibyte text round-trips like a `char8*`.
                    for &byte in text.as_bytes() {
                        self.append_to_string(s.clone(), id, Value::int(byte as i128, IrType::U8), IrType::U8);
                    }
                }
                InterpPart::Hole(e) => {
                    let (v, t) = self.expr(e, src);
                    match t {
                        IrType::Ref(rid) if rid == id => {
                            self.append_to_string(s.clone(), id, v, IrType::Ref(id));
                        }
                        IrType::U8 => {
                            self.append_to_string(s.clone(), id, v, IrType::U8);
                        }
                        IrType::Int { .. } => {
                            let w = self.coerce(v, t, IrType::I64);
                            self.append_to_string(s.clone(), id, w, IrType::I64);
                        }
                        IrType::Bool => {
                            self.append_to_string(s.clone(), id, v, IrType::Bool);
                        }
                        // No matching Append overload (float, refs…): the value
                        // was evaluated above for its effects; skip it.
                        _ => {}
                    }
                }
            }
        }
        (s, IrType::Ref(id))
    }

    /// Call the `String.Append` overload whose argument type is `arg_ty`,
    /// passing `s` as the receiver. A no-op if no such overload exists.
    fn append_to_string(&mut self, s: Value, id: StructId, arg: Value, arg_ty: IrType) {
        let sig = self.structs.methods[id.0 as usize]
            .get("Append")
            .and_then(|cands| cands.iter().find(|m| m.params.get(1) == Some(&arg_ty)))
            .cloned();
        if let Some(sig) = sig {
            self.fb.call(sig.full_name, vec![s, arg], IrType::Void);
        }
    }

    /// `delete x` → `newbf_free(base)`. The destructor is deferred (a later
    /// sprint).
    fn lower_delete(&mut self, operand: &Expr, src: &str) -> (Value, IrType) {
        // A heap array's allocation base is 8 bytes before its elements pointer
        // (the length header), so free that, not the elements pointer. This
        // `base = elements − 8` reconstruction is KEPT (memory-safety.md §A2):
        // `newbf_free` must receive exactly what `newbf_alloc` returned — in
        // Thunk mode (the run-corpus default) that goes straight to CRT `free`,
        // and the MS-T1 ledger keys each allocation by the alloc base too. So
        // only the symbol name changes (`free` → `newbf_free`); the −8 stays.
        if self.is_array_expr(operand, src)
        {
            let (ptr, _) = self.expr(operand, src);
            let base = self
                .fb
                .elem_addr(ptr, IrType::U8, Value::int(-8, IrType::I64));
            self.fb.call("newbf_free", vec![base], IrType::Void);
            return (Value::Const(Const::Undef(IrType::Void)), IrType::Void);
        }
        let (v, t) = self.expr(operand, src);
        // N14: `delete act` of a delegate value. Its `target` is either a
        // closure env (owned: freed) or the object of a bound method reference
        // (not owned: kept). An env starts with `CLOSURE_ENV_MAGIC`.
        if t == IrType::Struct(self.structs.func_struct) {
            let fid = self.structs.func_struct;
            let tmp = self.fb.alloca(IrType::Struct(fid));
            self.fb.store(tmp.clone(), v);
            let taddr = self.fb.field_addr(tmp, fid, 1);
            let target = self.fb.load(taddr, IrType::Ptr);
            // N15: an env target has its low bit set (env + 1).
            let ti = self.fb.cast(CastKind::PtrToInt, target.clone(), IrType::I64);
            let bit = self.fb.bin(IrBin::And, ti, Value::int(1, IrType::I64), IrType::I64);
            let is_env = self.fb.cmp(CmpPred::Ne, bit, Value::int(0, IrType::I64));
            let free_b = self.fb.create_block("dlg.free");
            let join_b = self.fb.create_block("dlg.join");
            self.fb.cond_br(is_env, free_b, join_b);
            self.fb.switch_to(free_b);
            let env = self.fb.elem_addr(target, IrType::U8, Value::int(-1, IrType::I64));
            self.fb.call("newbf_free", vec![env], IrType::Void);
            self.fb.br(join_b);
            self.fb.switch_to(join_b);
            if let Expr::Ident(s) = operand
                && let Some((bind_slot, _)) = self.lookup(s.text(src))
            {
                self.deregister_scope_binding(&bind_slot);
            }
            return (Value::Const(Const::Undef(IrType::Void)), IrType::Void);
        }
        if let IrType::Ref(id) = t {
            // MS-T4: an interface-typed `Ref` has no statically-known concrete
            // class, so its dtor chain can't be walked (`emit_destroy` indexes
            // `structs.bases[id]` assuming a concrete class). Take the bare
            // `newbf_free` branch — memory-correct (the block is freed), at the
            // cost of not running the dtor (resource cleanup lands with virtual
            // dtors through the `$header` vtable, memory-safety.md §10). This keeps
            // an interface id from ever reaching `emit_destroy` (asserted there).
            // N4: through an interface the concrete class is unknown — run
            // the real destructor chain from the object's ClassVData.
            if is_interface(self.structs, id) {
                self.emit_destroy_dynamic(v);
            } else {
                self.emit_destroy(v, id);
            }
        } else {
            self.fb.call("newbf_free", vec![v], IrType::Void);
        }
        // MS-T4: de-register an explicitly-`delete`d `scope`-bound local from the
        // open scope frames so the automatic frame cleanup does NOT free it again
        // (a now-fatal double-free under the Stomp guard). Match the binding's
        // storage slot recorded at `Stmt::Local`: a `Direct` entry is removed from
        // its frame's list; a `Slot` entry has its scope slot stored `null` (so the
        // null-guarded cleanup frees nothing) — correct even if the `delete` is on
        // a conditional path, since the not-deleted path leaves the slot non-null.
        if let Expr::Ident(s) = operand
            && let Some((bind_slot, _)) = self.lookup(s.text(src))
        {
            self.deregister_scope_binding(&bind_slot);
        }
        (Value::Const(Const::Undef(IrType::Void)), IrType::Void)
    }

    /// Remove the `scope`-tracking for the local whose storage slot is `bind_slot`
    /// (MS-T4 delete de-registration). For a `Direct` entry, drop it from its
    /// frame's list; for a `Slot` entry, emit `store null → slot` so the
    /// null-guarded frame cleanup is a no-op. Searches every open frame (the
    /// deleted binding may live in an outer frame than the current point).
    fn deregister_scope_binding(&mut self, bind_slot: &Value) {
        // Find which frame + which entry; collect the action, then apply it
        // (avoids holding a mutable borrow across the `store`).
        let mut found: Option<(usize, usize)> = None;
        for (fi, (_, frame)) in self.scope_allocs.iter().enumerate() {
            for (ei, a) in frame.iter().enumerate() {
                let slot = match a {
                    ScopeAlloc::Direct { bind_slot, .. } | ScopeAlloc::Slot { bind_slot, .. } => {
                        bind_slot.as_ref()
                    }
                    // A `foreach` Dispose hook has no bind_slot — never matches a
                    // `delete x` de-registration.
                    ScopeAlloc::DisposeHook { .. } | ScopeAlloc::StructDtor { .. } => None,
                    ScopeAlloc::RawSlot { bind_slot, .. } => bind_slot.as_ref(),
                };
                if slot == Some(bind_slot) {
                    found = Some((fi, ei));
                }
            }
        }
        if let Some((fi, ei)) = found {
            match self.scope_allocs[fi].1[ei].clone() {
                ScopeAlloc::Direct { .. } => {
                    self.scope_allocs[fi].1.remove(ei);
                }
                ScopeAlloc::Slot { slot, .. } | ScopeAlloc::RawSlot { slot, .. } => {
                    self.fb.store(slot, Value::Const(Const::Null));
                }
                // Unreachable: a Dispose hook never has a matching bind_slot.
                ScopeAlloc::DisposeHook { .. } | ScopeAlloc::StructDtor { .. } => {}
            }
        }
    }

    /// Run a class instance's destructor chain then free it: the derived dtor
    /// first, each base's next, root last (reverse of construction order), then
    /// `newbf_free`. Inheritance composes a base dtor into a derived that
    /// declares none, so the same symbol can repeat down the chain — dedup to
    /// call once. Shared by `delete` and `scope`-lifetime cleanup. `v` is the
    /// object base (what `newbf_alloc` returned), so it frees correctly in both
    /// Thunk (CRT free) and Stomp (ledger keyed by base) modes.
    fn emit_destroy(&mut self, v: Value, id: StructId) {
        // MS-T4: `emit_destroy` walks the dtor chain via `structs.bases[id]`,
        // which is only meaningful for a CONCRETE class. An interface id would
        // mis-walk the inheritance chain — callers (`lower_delete`, scope cleanup)
        // must route interface-typed deletes to the bare `newbf_free` branch
        // (memory-safety.md §6/§10). Fail loud if one ever reaches here.
        debug_assert!(
            !is_interface(self.structs, id),
            "emit_destroy called with interface id {id:?} — interface deletes must take the bare newbf_free branch"
        );
        // N4: a class some other class derives from may hold a more-derived
        // object; its real chain is in the object's ClassVData.
        if self.has_subclass(id) {
            return self.emit_destroy_dynamic(v);
        }
        for dtor in dtor_chain(self.structs, id) {
            self.fb.call(dtor, vec![v.clone()], IrType::Void);
        }
        // R-DE4: then the value-struct fields (an event's buffer, …).
        emit_field_dtors(&mut self.fb, self.structs, v.clone(), id, 0);
        self.fb.call("newbf_free", vec![v], IrType::Void);
    }

    /// N5: whether a local of value-struct type `sid` must be destroyed at
    /// scope exit: a value struct (not `$Func`, not the corlib `Multicast`)
    /// with its own `~this()` or with fields that need destroying.
    fn value_struct_needs_dtor(&self, sid: StructId) -> bool {
        if sid == self.structs.func_struct
            || !matches!(self.structs.kinds.get(sid.0 as usize), Some(StructKind::Value))
            || multicast_layout(self.structs).is_some_and(|(m, _)| m == sid)
        {
            return false;
        }
        self.structs.dtor_of(sid).is_some() || has_field_dtors(self.structs, sid)
    }

    /// Whether any class derives (directly or not) from `id`.
    fn has_subclass(&self, id: StructId) -> bool {
        self.structs.bases.iter().any(|b| *b == Some(id))
    }

    /// N4: destroy an object whose concrete class is not known statically (an
    /// interface-typed value, or a reference to a class with subclasses): call
    /// the destroy thunk in its ClassVData (`mDestroy`, null when the class has
    /// no destructor), then free. A null object is a no-op, as `delete null`.
    fn emit_destroy_dynamic(&mut self, v: Value) {
        let not_null = self.fb.cmp(CmpPred::Ne, v.clone(), Value::Const(Const::Null));
        let live_b = self.fb.create_block("del.live");
        let call_b = self.fb.create_block("del.dtor");
        let free_b = self.fb.create_block("del.free");
        let done_b = self.fb.create_block("del.done");
        self.fb.cond_br(not_null, live_b, done_b);
        self.fb.switch_to(live_b);
        let thunk = self.fb.load_destroy(v.clone());
        let has = self.fb.cmp(CmpPred::Ne, thunk.clone(), Value::Const(Const::Null));
        self.fb.cond_br(has, call_b, free_b);
        self.fb.switch_to(call_b);
        self.fb.call_indirect(thunk, vec![v.clone()], IrType::Void);
        self.fb.br(free_b);
        self.fb.switch_to(free_b);
        self.fb.call("newbf_free", vec![v], IrType::Void);
        self.fb.br(done_b);
        self.fb.switch_to(done_b);
    }

    /// Lower a method call `receiver.Method(args)`. Resolves the receiver's
    /// type, looks up the method (this-aware), and emits a direct call — passing
    /// the receiver as `this` for an instance method. Degrades (evaluating args
    /// for their effects) when the method can't be resolved.
    /// Whether `id` names a synthetic tuple struct (so `(a, b)` against it builds
    /// a tuple rather than being mistaken for a named-struct target).
    fn is_tuple_struct(&self, id: StructId) -> bool {
        self.structs.defs[id.0 as usize].name.starts_with("$tuple$")
    }

    /// A tuple-typed local/field target (`(int32,int32) t = (3,4)`) builds the
    /// tuple with element coercion to the declared field types. `None` if the
    /// target isn't a tuple struct or the initializer isn't a tuple literal.
    fn try_target_typed_tuple(
        &mut self,
        target: IrType,
        e: &Expr,
        src: &str,
    ) -> Option<(Value, IrType)> {
        let IrType::Struct(id) = target else {
            return None;
        };
        if !self.is_tuple_struct(id) {
            return None;
        }
        let Expr::Tuple { elems, .. } = e else {
            return None;
        };
        self.build_tuple(Some(id), elems, src)
    }

    /// Build a tuple value: a synthetic value struct whose fields "0".."n-1" hold
    /// the elements. With a `target` (from a tuple-typed annotation) each element
    /// coerces to its declared field type; without one the shape is inferred from
    /// the element types and matched against a registered tuple. `None` if no
    /// matching tuple struct exists or the arity differs.
    fn build_tuple(
        &mut self,
        target: Option<StructId>,
        elems: &[Expr],
        src: &str,
    ) -> Option<(Value, IrType)> {
        let vals: Vec<(Value, IrType)> = elems.iter().map(|e| self.expr(e, src)).collect();
        let id = match target {
            Some(id) => id,
            None => {
                let etys: Vec<IrType> = vals.iter().map(|(_, t)| *t).collect();
                *self.structs.tuples.get(&type_codes(&etys))?
            }
        };
        let ftys: Vec<IrType> = self.structs.defs[id.0 as usize]
            .fields
            .iter()
            .map(|f| f.ty)
            .collect();
        if ftys.len() != vals.len() {
            return None;
        }
        let ty = IrType::Struct(id);
        let slot = self.fb.alloca(ty);
        for (i, (v, vt)) in vals.into_iter().enumerate() {
            let cv = self.coerce(v, vt, ftys[i]);
            let fp = self.fb.field_addr(slot.clone(), id, i as u32);
            self.fb.store(fp, cv);
        }
        Some((self.fb.load(slot, ty), ty))
    }

    /// A target-typed `.(args)` constructor-invocation shorthand against a
    /// value-struct `target` (e.g. `Vec2 v = .(2, 3)` / `return .(x, y)`).
    /// `None` unless `target` is a value struct and `e` is the `.( … )` form
    /// (a `Call` whose callee is a bare-`.` `DotIdent`, distinct from a named
    /// `.Case(...)` enum constructor).
    fn try_target_typed_ctor(
        &mut self,
        target: IrType,
        e: &Expr,
        src: &str,
    ) -> Option<(Value, IrType)> {
        let IrType::Struct(id) = target else {
            return None;
        };
        let Expr::Call { callee, args, .. } = e else {
            return None;
        };
        let Expr::DotIdent { name, .. } = &**callee else {
            return None;
        };
        if name.text(src) != "." {
            return None; // `.Case(args)` is an enum constructor, not this
        }
        Some(self.construct_value_struct(id, args, src))
    }

    /// Apply constant field default initializers (`int32 v = 9;`) to the object
    /// at `obj` (a pointer to the body), for `id` and every base in its chain.
    /// Keyed by field name so it survives inheritance's field reindexing. Run at
    /// construction, before the constructor body, so a ctor can still override.
    fn emit_field_inits(&mut self, obj: Value, id: StructId) {
        // Collect (field name, const) for id and its bases (most-derived first;
        // names are unique across a hierarchy, so order doesn't matter).
        let mut inits: Vec<(String, Const)> = Vec::new();
        let mut cur = Some(id);
        while let Some(cid) = cur {
            if let Some(list) = self.structs.field_inits.get(&cid) {
                inits.extend(list.iter().cloned());
            }
            cur = self.structs.bases[cid.0 as usize];
        }
        // N4/DE: an `event` field starts as the empty Multicast (heap memory is
        // not zeroed), so its first `+=` allocates and an unsubscribed raise
        // calls nothing.
        if let Some((mid, [fi, fc, fcap])) = multicast_layout(self.structs) {
            let evs: Vec<u32> = self.structs.defs[id.0 as usize]
                .fields
                .iter()
                .enumerate()
                .filter(|(_, f)| f.ty == IrType::Struct(mid))
                .map(|(i, _)| i as u32)
                .collect();
            for idx in evs {
                let fp = self.fb.field_addr(obj.clone(), id, idx);
                let a = self.fb.field_addr(fp.clone(), mid, fi);
                self.fb.store(a, Value::Const(Const::Null));
                let a = self.fb.field_addr(fp.clone(), mid, fc);
                self.fb.store(a, Value::int(0, IrType::I64));
                let a = self.fb.field_addr(fp, mid, fcap);
                self.fb.store(a, Value::int(0, IrType::I64));
            }
        }
        for (name, c) in inits {
            if let Some(idx) = self.structs.defs[id.0 as usize]
                .fields
                .iter()
                .position(|f| f.name == name)
            {
                let fp = self.fb.field_addr(obj.clone(), id, idx as u32);
                self.fb.store(fp, Value::Const(c));
            }
        }
        // N8: then the non-constant initializers, base type's first.
        let mut chain = Vec::new();
        let mut cur = Some(id);
        while let Some(cid) = cur {
            chain.push(cid);
            cur = self.structs.bases[cid.0 as usize];
        }
        for cid in chain.into_iter().rev() {
            if self.structs.field_init_dyn.contains_key(&cid) {
                let sym = format!("{}$finit", self.structs.prefixes[cid.0 as usize]);
                self.fb.call(sym, vec![obj.clone()], IrType::Void);
            }
            if let Some(exts) = self.structs.field_init_ext.get(&cid) {
                for (suffix, _) in exts {
                    let sym = format!("{}{}", self.structs.prefixes[cid.0 as usize], suffix);
                    self.fb.call(sym, vec![obj.clone()], IrType::Void);
                }
            }
        }
    }

    /// Stack-construct a value struct: alloca a slot, apply constant field
    /// defaults, run the arity-matched constructor through it (`this` is a pointer
    /// to the body), and load the initialized value. With no matching ctor the
    /// slot keeps its field defaults (or is left as-is when there are none).
    fn construct_value_struct(&mut self, id: StructId, args: &[Expr], src: &str) -> (Value, IrType) {
        let ty = IrType::Struct(id);
        let slot = self.fb.alloca(ty);
        // N10: a value struct starts all-zero (Beef's rule); field
        // initializers and the ctor then overwrite what they set.
        self.fb.store(slot.clone(), Value::Const(Const::Zero(ty)));
        self.emit_field_inits(slot.clone(), id);
        // TA-6 fork (§3.7, mirrors TA-5/TA-3): the hot path is "no pending args" —
        // a single O(args) syntactic scan gates the two-phase machinery. With no
        // pending dot-form arg the EXISTING arity-only `ctor_for` + eager loop runs
        // verbatim (byte-identical to pre-TA-6). When any arg is a pending dot-form,
        // resolve the ctor with the shape gate (`ctor_for_partial`) and emit the
        // final args via `finish_args` against the ctor's params past the leading
        // `this`; pending slots are lowered NOW against their formal param type.
        //
        // **Nesting** (`.( .(…), .(…) )`): an inner `.(…)` arg is itself pending, so
        // `finish_args` back-fills it via `lower_arg_targeted(inner_param_ty, …)` →
        // `try_target_typed_ctor` → `construct_value_struct` (REENTRANT). The inner
        // call runs its OWN Phase-1/`finish_args` against the inner ctor's params on
        // its OWN fresh stack-local `partial`/`shapes`/`slot` — no shared-state
        // clobber (these vectors and the alloca are function-local; only `self.fb`,
        // the intended emission target, is shared). All emission stays in the
        // current block, so every value dominates the single terminal ctor `call`.
        if args.iter().any(|a| arg_is_pending(a, src)) {
            let (partial, shapes) = self.lower_args_phase1(args, src);
            if let Some(ctor) = self.structs.ctor_for_partial(id, &shapes) {
                // Formal params exclude the leading `this` (the slot, prepended
                // below). Ctors are not variadic.
                let formal: Vec<IrType> = ctor.params[1..].to_vec();
                let mut call_args = vec![slot.clone()];
                call_args.extend(self.finish_args(&formal, None, partial, args, src, &ctor.defaults.clone()));
                self.fb.call(ctor.full_name, call_args, IrType::Void);
            }
        } else if self.structs.ctor_for(id, args.len()).is_some() {
            // N9: lower the arguments, then pick the same-arity ctor whose
            // parameter types fit them best.
            let vals: Vec<(Value, IrType)> = args.iter().map(|a| self.expr(a, src)).collect();
            let tys: Vec<IrType> = vals.iter().map(|(_, t)| *t).collect();
            let ctor = self.structs.ctor_for_tys(id, &tys).expect("an arity match exists");
            let mut call_args = vec![slot.clone()];
            for (i, (v, t)) in vals.into_iter().enumerate() {
                let pt = ctor.params.get(i + 1).copied().unwrap_or(t);
                call_args.push(self.coerce(v, t, pt));
            }
            self.fb.call(ctor.full_name, call_args, IrType::Void);
        }
        (self.fb.load(slot, ty), ty)
    }

    /// A target-typed `.{ field = value }` initializer against a known `target`
    /// (a local's declared type, an assignment place, a return type). `None` if
    /// `e` isn't an `Initializer`.
    ///
    /// **TA-1 silent-undef fix (§3.4 / §2 critical asymmetry):** a *leading-dot*
    /// `.{ }` (a `DotIdent` base) only has a meaning the first slice can build for
    /// a **value struct** `Struct(id)`. For any other target — notably a `Ref(id)`
    /// (class) — `lower_initializer` used to return a silent `(undef(Ref(id)),
    /// Ref(id))` that the `.or_else` chain accepted, masking a real hole. We now
    /// **decline** (return `None`) for a `.{ }` whose target isn't `Struct(id)`,
    /// mirroring `try_target_typed_ctor`'s `Struct(id)` gate, so the caller falls
    /// through to its plain path instead of accepting an undef. (`.{ }` against a
    /// class — `new`-allocate + run field inits + assign entries — is a documented
    /// follow-up, §10.) A concrete-base initializer (`new T() { … }` / `Type
    /// { … }`) is unaffected: it never hit the undef arm and still lowers here.
    fn try_target_typed_initializer(
        &mut self,
        target: IrType,
        e: &Expr,
        src: &str,
    ) -> Option<(Value, IrType)> {
        if let Expr::Initializer { base, entries, .. } = e {
            // Decline a leading-dot `.{ }` whose target is not a value struct —
            // the only shape `lower_initializer` would answer with a silent undef.
            if is_dot_init_base(base) && !matches!(target, IrType::Struct(_)) {
                return None;
            }
            return Some(self.lower_initializer(base, entries, Some(target), src));
        }
        None
    }

    /// Lower an object/collection initializer: obtain the object (a fresh value-
    /// struct slot for a target-typed `.{ }`, or the reference/struct the `base`
    /// evaluates to — e.g. `new T()`), then store each `field = value` entry into
    /// the matching field. Returns the initialized value (the struct, or the ref).
    fn lower_initializer(
        &mut self,
        base: &Expr,
        entries: &[Expr],
        target: Option<IrType>,
        src: &str,
    ) -> (Value, IrType) {
        // Resolve the object to write into: `(write-pointer, struct id, is value
        // struct)`. A `.{ }` (DotIdent base) target-types to `target`; otherwise
        // the base is evaluated (a class ref writes in place; a struct value is
        // spilled to a slot so its fields are addressable).
        let (obj, id, is_value) = if matches!(base, Expr::DotIdent { .. }) {
            match target {
                Some(IrType::Struct(id)) => {
                    let slot = self.fb.alloca(IrType::Struct(id));
                    // N10: zero first, then field defaults; explicit entries
                    // below (in assign_init_fields) override them.
                    self.fb.store(slot.clone(), Value::Const(Const::Zero(IrType::Struct(id))));
                    self.emit_field_inits(slot.clone(), id);
                    (slot, id, true)
                }
                Some(IrType::Ref(id)) => {
                    let (v, _) = self.expr(base, src);
                    let _ = v;
                    return (undef(IrType::Ref(id)), IrType::Ref(id));
                }
                _ => return (undef(IrType::I64), IrType::I64),
            }
        } else {
            // N9: `.(args) { … }` against a value-struct target constructs it
            // first (the `.(args)` path), then applies the entries.
            let (v, t) = match (base, target) {
                (Expr::Call { args, .. }, Some(IrType::Struct(tid)))
                    if is_dot_init_base(base) && !self.structs.enum_cases.contains_key(&tid) =>
                {
                    self.construct_value_struct(tid, args, src)
                }
                // N12: `S { mA = 2 }` — a bare value-struct name: its default
                // construction, then the entries.
                (Expr::Ident(n), _)
                    if self.lookup(n.text(src)).is_none()
                        && let Some(IrType::Struct(tid)) = self.structs.ty_of(n.text(src))
                        && !self.structs.enum_cases.contains_key(&tid) =>
                {
                    self.construct_value_struct(tid, &[], src)
                }
                _ => self.expr(base, src),
            };
            match t {
                IrType::Ref(id) => (v, id, false),
                IrType::Struct(id) => {
                    let slot = self.fb.alloca(t);
                    self.fb.store(slot.clone(), v);
                    (slot, id, true)
                }
                _ => {
                    if !entries.is_empty() {
                        self.diag_at(base.span(), src, "this initializer's object has no type NewBF can resolve here");
                    }
                    return (v, t);
                }
            }
        };
        self.assign_init_fields(obj.clone(), id, entries, src);
        if is_value {
            (self.fb.load(obj, IrType::Struct(id)), IrType::Struct(id))
        } else {
            (obj, IrType::Ref(id))
        }
    }

    /// Apply each initializer entry to the object at `obj` (a pointer to the
    /// struct body / the class reference). A `field = value` entry stores into the
    /// matching field (an object initializer); a bare value entry is added via the
    /// type's `Add` method when it has one (a collection initializer, e.g.
    /// `new List<int>() { 1, 2, 3 }`). Unrecognized entries are ignored.
    fn assign_init_fields(&mut self, obj: Value, id: StructId, entries: &[Expr], src: &str) {
        let fields: Vec<(String, IrType)> = self.structs.defs[id.0 as usize]
            .fields
            .iter()
            .map(|f| (f.name.clone(), f.ty))
            .collect();
        let add_sigs = self.structs.methods[id.0 as usize].get("Add").cloned();
        for entry in entries {
            if let Expr::Error(sp) = entry {
                self.diag_at(
                    *sp,
                    src,
                    "member declarations, blocks and `[k] = v` entries inside an initializer are not supported yet",
                );
                continue;
            }
            if let Expr::Assign { target: tgt, value, .. } = entry
                && let Expr::Ident(nm) = &**tgt
                && let Some(i) = fields.iter().position(|(n, _)| n == nm.text(src))
            {
                let (v, vt) = self.lower_arg_targeted(fields[i].1, value, src)
                    .unwrap_or_else(|| self.expr(value, src));
                let cv = self.coerce(v, vt, fields[i].1);
                let fp = self.fb.field_addr(obj.clone(), id, i as u32);
                self.fb.store(fp, cv);
            } else if let Expr::Assign { target: tgt, value, .. } = entry {
                // N10: `Prop = v` calls the property's setter (on the type or a
                // base). Anything else is a diagnostic, never a dropped entry.
                let setter = match &**tgt {
                    Expr::Ident(nm) => {
                        let key = format!("set_{}", nm.text(src));
                        let mut cur = Some(id);
                        let mut found = None;
                        while let Some(c) = cur {
                            if let Some(sig) = self.structs.methods[c.0 as usize]
                                .get(&key)
                                .and_then(|v| v.iter().find(|m| m.is_instance && m.params.len() == 2))
                            {
                                found = Some(sig.clone());
                                break;
                            }
                            cur = self.structs.bases[c.0 as usize];
                        }
                        found
                    }
                    _ => None,
                };
                if let Some(sig) = setter {
                    let (v, vt) = self.lower_arg_targeted(sig.params[1], value, src)
                        .unwrap_or_else(|| self.expr(value, src));
                    let cv = self.coerce(v, vt, sig.params[1]);
                    self.fb.call(sig.full_name, vec![obj.clone(), cv], sig.ret);
                } else {
                    self.diag_at(tgt.span(), src, "this initializer entry names no field or settable property");
                }
            } else if let Some(cands) = &add_sigs {
                // Collection initializer: `obj.Add(entry)`.
                let (v, vt) = self.expr(entry, src);
                if let Some(sig) = pick_overload_dflt(cands, &[vt], true).cloned() {
                    let arg = self.coerce(v, vt, sig.params[1]);
                    let mut call_args = vec![obj.clone(), arg];
                    self.append_defaults(&sig, 1, &mut call_args);
                    self.fb.call(sig.full_name, call_args, sig.ret);
                } else {
                    self.diag_at(entry.span(), src, "no `Add` method takes this initializer entry");
                }
            } else {
                self.diag_at(entry.span(), src, "this initializer entry is not a field, a property or an `Add` value");
            }
        }
    }

    /// Lower a call argument. A `ref`/`out` argument is passed *by address*: the
    /// operand's lvalue (a pointer to its storage) becomes the argument value
    /// (typed `Ptr`), so the callee — whose matching param is also `Ptr` — can
    /// mutate the caller's variable. Every other argument is an ordinary value.
    fn arg_value(&mut self, a: &Expr, src: &str) -> (Value, IrType) {
        if let Expr::Prefix {
            kw: PrefixKw::Ref | PrefixKw::Out,
            operand,
            ..
        } = a
            && let Some((addr, _)) = self.lvalue(operand, src)
        {
            return (addr, IrType::Ptr);
        }
        self.expr(a, src)
    }

    /// FV-T6b: record the resolved callee function-parameter signatures for any
    /// INLINE-lambda arguments of a call, so the emit pass can bind each lambda
    /// body's params at the right IR types. `param_fn_sigs` is the resolved
    /// callee's per-EXPLICIT-param inner `(ret, ptys)` (`None` for a non-function
    /// param), parallel to `args` (no leading `this`). For each arg that is an
    /// `Expr::Lambda` collected with a `$lambdaN` symbol (T6a), key its recorded
    /// signature into `inline_lambda_sigs`. A no-op when the callee has no
    /// function params (`param_fn_sigs` empty) — the common hot path. Must be
    /// called BEFORE lowering the args (so the symbol is bound before
    /// `Expr::Lambda` lowers and `emit_closure` runs in the later emit pass);
    /// calling it twice is idempotent (same key → same value).
    fn record_inline_lambda_sigs(
        &self,
        param_fn_sigs: &[Option<(IrType, Vec<IrType>)>],
        args: &[Expr],
    ) {
        if param_fn_sigs.is_empty() {
            return;
        }
        for (i, a) in args.iter().enumerate() {
            // Look through `(x => …)` and an allocated lambda
            // (`scope [&] (x) => …`, `new () => …`).
            let e = lambda_core(a);
            if let Expr::Lambda { span, .. } = e
                && let Some(sym) = self.structs.lambda_names.get(span)
                && let Some(Some((ret, ptys))) = param_fn_sigs.get(i)
            {
                self.structs
                    .inline_lambda_sigs
                    .borrow_mut()
                    .insert(sym.clone(), (*ret, ptys.clone()));
            }
        }
    }

    /// FV-T7: if `e` is a lambda returned directly from the current method
    /// (`return x => x + n;`), key its recorded `$lambdaN` symbol into
    /// `inline_lambda_sigs` with the method's declared return signature
    /// (`ret_fn_sig`), so the emit pass binds the lambda body's params at the
    /// resolved types. The return-position analogue of [`Self::record_inline_lambda_sigs`]
    /// (which target-types a call-arg lambda from the callee param sig). A no-op
    /// when the return type isn't a function type (`ret_fn_sig` is `None`) or `e`
    /// isn't a collected lambda. Idempotent (same key → same value).
    fn record_return_lambda_sig(&self, e: &Expr) {
        let Some((ret, ptys)) = self.ret_fn_sig.clone() else {
            return;
        };
        // Look through `(x => …)` and `new`/`scope` of a lambda.
        if let Expr::Lambda { span, .. } = lambda_core(e)
            && let Some(sym) = self.structs.lambda_names.get(span)
        {
            self.structs
                .inline_lambda_sigs
                .borrow_mut()
                .insert(sym.clone(), (ret, ptys));
        }
    }

    /// Whether class `c` is `t` or a transitive subclass of it (walks `bases`).
    fn is_subtype_of(&self, c: StructId, t: StructId) -> bool {
        let mut cur = Some(c);
        while let Some(id) = cur {
            if id == t {
                return true;
            }
            cur = self.structs.bases[id.0 as usize];
        }
        false
    }

    /// The runtime type test behind `is`/`as`: true iff `obj`'s `$header` (its
    /// runtime vtable pointer) equals the vtable of `tid` or of any class derived
    /// from it — the set is fixed at compile time. Emitted as an OR-chain of
    /// pointer equalities. `None` if no class in `tid`'s subtree carries a vtable
    /// (e.g. a non-virtual class), since the header tag isn't available then.
    ///
    /// `tid` may be a CLASS or an INTERFACE: for a class the target set is the
    /// subtree under `tid` (`is_subtype_of`); for an interface it is every class
    /// whose transitively-flattened `iface_bases` contains `tid` (so `x is IA`
    /// holds for a class implementing only `IB : IA`). The source value `obj`
    /// may itself be interface-typed — its `$header` is read via a RAW
    /// pointer-indexed GEP (offset 0), never `field_addr`, because an interface
    /// id has an empty `StructDef` and would make `field_addr` invalid.
    fn type_test(&mut self, obj: Value, tid: StructId) -> Option<Value> {
        let tid_is_iface = is_interface(&self.structs, tid);
        let targets: Vec<StructId> = (0..self.structs.defs.len() as u32)
            .map(StructId)
            .filter(|&c| {
                if self.structs.vimpls[c.0 as usize].is_empty() {
                    return false;
                }
                if tid_is_iface {
                    self.structs.iface_bases[c.0 as usize].contains(&tid)
                } else {
                    self.is_subtype_of(c, tid)
                }
            })
            .collect();
        if targets.is_empty() {
            return None;
        }
        // Read `$header` (offset 0) via a raw pointer-indexed GEP, so the test
        // works even when the SOURCE value is interface-typed (empty StructDef).
        let hdr_addr = self
            .fb
            .elem_addr(obj, IrType::Ptr, Value::int(0, IrType::I64));
        let hdr = self.fb.load(hdr_addr, IrType::Ptr);
        let mut acc: Option<Value> = None;
        for c in targets {
            // RF-T2: compare `$header` against the ClassVData global `new` now
            // stores (was the bare `vtable_name`), so `is`/`as` stay correct.
            let vt = self
                .fb
                .global_addr(classvdata_name(&self.structs.prefixes[c.0 as usize]));
            let eq = self.fb.cmp(CmpPred::Eq, hdr.clone(), vt);
            acc = Some(match acc {
                None => eq,
                Some(a) => self.fb.bin(IrBin::Or, a, eq, IrType::Bool),
            });
        }
        acc
    }

    /// Resolve a type-name expression (the RHS of `is`/`as`) to a class id.
    fn type_id_of(&self, ty_expr: &Expr, src: &str) -> Option<StructId> {
        match ty_expr {
            Expr::Ident(s) => self.structs.by_name.get(s.text(src)).copied(),
            Expr::Paren { inner, .. } => self.type_id_of(inner, src),
            // GI-T4 (Seam F'): a generic RHS (`obj is IFaceD<int16>`) names a
            // monomorph: lower the args through the current env, mangle, and
            // look the mono up (`None` when never instantiated — then no object
            // can be of that type and the test is `false`/`null`).
            Expr::Generic { base, args, .. } => {
                let Expr::Ident(name) = base.as_ref() else {
                    return None;
                };
                let argtys: Vec<IrType> = args
                    .iter()
                    .map(|a| lower_ty_env(a, src, self.structs, self.env))
                    .collect();
                let mangled = mangle_generic(name.text(src), &argtys);
                self.structs.by_name.get(&mangled).copied()
            }
            _ => None,
        }
    }

    /// `obj is T` → a `bool`. False when `obj` isn't a reference, `T` isn't a
    /// known class, or the test can't be expressed via vtable tags.
    fn lower_is(&mut self, lhs: &Expr, rhs: &Expr, src: &str) -> (Value, IrType) {
        let (ov, ot) = self.expr(lhs, src);
        // `ot` may be `Ref(class)` or `Ref(iface)` — both are pointer-like and
        // carry a `$header` at offset 0; `type_test` reads it via a raw GEP.
        if let IrType::Ref(_) = ot
            && let Some(tid) = self.type_id_of(rhs, src)
            && let Some(test) = self.type_test(ov, tid)
        {
            return (test, IrType::Bool);
        }
        (Value::bool(false), IrType::Bool)
    }

    /// `obj as T` → `obj` typed as `T` when the runtime type matches, else `null`.
    fn lower_as(&mut self, lhs: &Expr, rhs: &Expr, src: &str) -> (Value, IrType) {
        let (ov, ot) = self.expr(lhs, src);
        // `ot` may be `Ref(class)` or `Ref(iface)`. `as IFace` returns
        // `Ref(iface_id)` (pointer-like; the typed-null `select` verifies).
        if let IrType::Ref(_) = ot
            && let Some(tid) = self.type_id_of(rhs, src)
            && let Some(test) = self.type_test(ov.clone(), tid)
        {
            let null = Value::Const(Const::Null);
            let r = self.fb.select(test, ov, null, IrType::Ref(tid));
            return (r, IrType::Ref(tid));
        }
        (Value::Const(Const::Null), IrType::Ptr)
    }

    /// `a?.field` — evaluate `a` once; if it's null the result is the field's
    /// default (`null`/`0`), else `a.field`. Lowered as a null test + branch with
    /// a phi join. Exactly right for a reference-typed field (null default); for a
    /// value field it yields `0` rather than Beef's `T?` (a documented
    /// simplification). Falls back to a plain read if `a` isn't a reference or the
    /// member isn't a stored field.
    fn lower_conditional_member(&mut self, base: &Expr, name: &str, src: &str) -> (Value, IrType) {
        let (bv, bt) = self.expr(base, src);
        let IrType::Ref(id) = bt else {
            // Non-reference base can't be null here — read the member plainly.
            return self.member_field_on(bv, bt, name);
        };
        // Resolve the field's index + type from the reference's layout.
        let field = self.structs.defs[id.0 as usize]
            .fields
            .iter()
            .position(|f| f.name == name)
            .map(|i| (i as u32, self.structs.defs[id.0 as usize].fields[i].ty));
        let Some((idx, fty)) = field else {
            // Not a plain field (a property/method) — degrade to a guarded plain
            // read isn't worth it; just read non-conditionally on the value.
            return self.member_field_on(bv, bt, name);
        };
        let is_null = self.fb.cmp(CmpPred::Eq, bv.clone(), Value::Const(Const::Null));
        let entry = self.fb.current_block();
        let nonnull_b = self.fb.create_block("qdot.nonnull");
        let join_b = self.fb.create_block("qdot.join");
        self.fb.cond_br(is_null, join_b, nonnull_b);
        self.switch(nonnull_b);
        let fp = self.fb.field_addr(bv, id, idx);
        let v = self.fb.load(fp, fty);
        let nn_end = self.fb.current_block();
        self.fb.br(join_b);
        self.switch(join_b);
        let r = self
            .fb
            .phi(vec![(entry, zero_of(fty)), (nn_end, v)], fty);
        (r, fty)
    }

    /// `a?.M(args)` — null-guard a method call. Evaluates `a` once for the null
    /// test; the non-null branch performs the ordinary call (which re-resolves the
    /// receiver — safe because `?.` is only short-circuited for a side-effect-free
    /// base: an identifier, `this`, or a member/index chain). The result joins the
    /// method's default on the null path. A `void` method needs no value.
    fn lower_conditional_call(
        &mut self,
        base: &Expr,
        mname: &str,
        args: &[Expr],
        src: &str,
    ) -> (Value, IrType) {
        let (bv, bt) = self.expr(base, src);
        if !matches!(bt, IrType::Ref(_)) || !is_idempotent(base) {
            // Can't null-guard (non-reference or effectful base) — call plainly.
            return self.lower_method_call(base, mname, args, src);
        }
        let is_null = self.fb.cmp(CmpPred::Eq, bv, Value::Const(Const::Null));
        let entry = self.fb.current_block();
        let nonnull_b = self.fb.create_block("qcall.nonnull");
        let join_b = self.fb.create_block("qcall.join");
        self.fb.cond_br(is_null, join_b, nonnull_b);
        self.switch(nonnull_b);
        let (rv, rty) = self.lower_method_call(base, mname, args, src);
        let nn_end = self.fb.current_block();
        self.fb.br(join_b);
        self.switch(join_b);
        if rty == IrType::Void {
            return (Value::Const(Const::Undef(IrType::Void)), IrType::Void);
        }
        let r = self.fb.phi(vec![(entry, zero_of(rty)), (nn_end, rv)], rty);
        (r, rty)
    }

    /// Read field `name` directly from an already-evaluated base value (used when
    /// a `?.` base turns out to be non-null-able or the member isn't a field).
    fn member_field_on(&mut self, bv: Value, bt: IrType, name: &str) -> (Value, IrType) {
        let id = match bt {
            IrType::Ref(id) | IrType::Struct(id) => id,
            _ => return (undef(IrType::I64), IrType::I64),
        };
        let body = if matches!(bt, IrType::Ref(_)) {
            bv
        } else {
            // A struct value has no address here; defaulting keeps the IR valid.
            return (undef(IrType::I64), IrType::I64);
        };
        match self.structs.defs[id.0 as usize]
            .fields
            .iter()
            .position(|f| f.name == name)
        {
            Some(i) => {
                let fty = self.structs.defs[id.0 as usize].fields[i].ty;
                let fp = self.fb.field_addr(body, id, i as u32);
                (self.fb.load(fp, fty), fty)
            }
            None => (undef(IrType::I64), IrType::I64),
        }
    }

    /// Lower a generic-method call `base<targs>(args)`. Mirrors
    /// `lower_method_call`'s three shapes, but resolves against the
    /// `gen_method_sigs` composite key `(owner, name, type_codes)`:
    /// - **bare `M<T>(x)`** (`base` is `Ident`): owner candidates `[cur_type,
    ///   None]`; an instance method prepends the current `this`.
    /// - **qualified static `Type.M<T>(x)`** (`base` is `Member` whose receiver
    ///   names a type): owner candidates `[by_name[Type], None]`; receiver-less.
    /// - **instance `recv.M<T>(args)`** (`base` is `Member` with a value
    ///   receiver): owner = `instance_recv_owner(recv)` — the SAME rule the
    ///   collector used (R4) — prepend `struct_base(recv)`'s body pointer.
    ///
    /// Returns `None` (no IR emitted) when no key resolves — an unsupported
    /// instance receiver or an absent monomorph — so the caller diagnoses
    /// cleanly instead of emitting a dangling call.
    fn lower_generic_call(
        &mut self,
        base: &Expr,
        mname: &str,
        targs: &[AstType],
        args: &[Expr],
        src: &str,
    ) -> Option<(Value, IrType)> {
        let argtys: Vec<IrType> = targs
            .iter()
            .map(|a| lower_ty_env(a, src, self.structs, self.env))
            .collect();
        self.lower_generic_call_tys(base, mname, &argtys, args, src)
    }

    /// [`Self::lower_generic_call`] at concrete type arguments `argtys` —
    /// spelled at the call, or N8-inferred from the value arguments.
    fn lower_generic_call_tys(
        &mut self,
        base: &Expr,
        mname: &str,
        argtys: &[IrType],
        args: &[Expr],
        src: &str,
    ) -> Option<(Value, IrType)> {
        let codes = type_codes(argtys);
        // A non-capturing resolver (takes the table explicitly) so it never holds
        // a `self` borrow across the later `&mut self` IR emission.
        let lookup_sig = |t: &StructTable, owner: Option<StructId>| -> Option<MethodSig> {
            t.gen_method_sigs
                .get(&(owner, mname.to_string(), codes.clone()))
                .cloned()
        };

        // Classify the callee base shape (mirrors `lower_method_call`).
        let (sig, recv): (MethodSig, Option<(Value, StructId)>) = match base {
            // Bare `M<T>(x)`: same-class (`cur_type`) then the retained `None`
            // bucket (bare cross-class static, e.g. `list_hof.bf`'s `Map`).
            Expr::Ident(_) => {
                let sig = [self.cur_type, None]
                    .into_iter()
                    .find_map(|o| lookup_sig(self.structs, o))?;
                // An instance same-class generic call (`Wrap<int32>(x)` inside
                // another instance method) prepends the current `this`.
                let recv = if sig.is_instance {
                    let (slot, ty @ IrType::Ref(id)) = self.this_slot.clone()? else {
                        return None;
                    };
                    Some((self.fb.load(slot, ty), id))
                } else {
                    None
                };
                (sig, recv)
            }
            Expr::Member { base: mbase, .. } => {
                // Qualified static `Type.M<T>(x)`: the receiver names a registered
                // type. `[by_name[Type], None]` — receiver-less.
                let qual_static = qualified_gen_owner(mbase, src, self.structs).and_then(|tid| {
                    [Some(tid), None]
                        .into_iter()
                        .find_map(|o| lookup_sig(self.structs, o))
                        .filter(|s| !s.is_instance)
                });
                if let Some(sig) = qual_static {
                    (sig, None)
                } else {
                    // Instance `recv.M<T>(args)`: resolve the receiver owner with
                    // the SAME rule the collector used (R4), look up the key, then
                    // get a real body pointer via `struct_base`.
                    let owner = {
                        let lookup = |n: &str| self.lookup(n).map(|(_, ty)| ty);
                        instance_recv_owner(
                            mbase,
                            src,
                            &lookup,
                            self.cur_type,
                            self.env,
                            self.structs,
                        )?
                    };
                    let sig = lookup_sig(self.structs, Some(owner))?;
                    if !sig.is_instance {
                        return None;
                    }
                    let (body_ptr, owner_id) = self.struct_base(mbase, src)?;
                    // The collector and `struct_base` must agree on the owner, or
                    // the prepended `this` would mismatch the symbol's ABI.
                    debug_assert_eq!(
                        owner_id, owner,
                        "generic instance-call owner skew: struct_base={owner_id:?} \
                         collector={owner:?} (R4)"
                    );
                    (sig, Some((body_ptr, owner_id)))
                }
            }
            _ => return None,
        };

        // Value-arity guard (mirrors the old `sig.params.len() == args.len()`
        // gate and `pick_overload`'s arity discrimination): the composite key
        // `(owner, name, type_codes)` cannot distinguish two same-type-arg
        // overloads of differing *value* arity (e.g. `Test<T>()` vs
        // `Test<T>(T)`), so the recorded sig may be the wrong overload. Bail out
        // (no IR) on a value-arity mismatch — a clean diagnosis, never a
        // mis-arity call — so a colliding overload falls through gracefully.
        let leading = if recv.is_some() { 1 } else { 0 };
        let formal_len = sig.params.len() - leading;
        let arity_ok = match sig.variadic {
            Some(_) => args.len() + 1 >= formal_len, // fixed params + a (possibly empty) T[]
            None => args.len() == formal_len,
        };
        if !arity_ok {
            return None;
        }

        // FV-T6b: before evaluating the args, record any INLINE-lambda arg's
        // param types from this resolved generic-method sig (`param_fn_sigs` is
        // by explicit param, parallel to `args` — the leading `this` is not in
        // it). This is the headline path: `xs.Map<int32>(x => x*10)` — the `x`
        // binds at the callee's `function R(T) f` param type.
        self.record_inline_lambda_sigs(&sig.param_fn_sigs, args);

        // Build the call args: a leading `this` for an instance method, then the
        // explicit args coerced to the signature's formal params (variadic-aware).
        let mut call_args: Vec<Value> = Vec::with_capacity(args.len() + 1);
        if let Some((body_ptr, _)) = &recv {
            call_args.push(body_ptr.clone());
        }
        // TA-7 fork (§3.7/§3.8 #3, mirrors the TA-3/TA-4 forks): a generic-method
        // call resolves its monomorph by the EXPLICIT type-args (the mangled key),
        // not the value args — so the `sig` is already chosen here, no overload
        // picking. With a pending dot-form value arg, back-fill it against the
        // pre-built `gen_method_sigs` param type, UN-OFFSET past any leading `this`
        // (`formal = &sig.params[leading..]`: `leading = 1` for an instance call's
        // already-prepended receiver, `0` for a static one). The hot path (no
        // pending args) runs the eager `arg_vals` loop below verbatim.
        if args.iter().any(|a| arg_is_pending(a, src)) {
            let (partial, _shapes) = self.lower_args_phase1(args, src);
            let formal: Vec<IrType> = sig.params[leading..].to_vec();
            self.arg_enum_hints = self.enum_hints_of(&sig.full_name);
            call_args.extend(self.finish_args(&formal, sig.variadic, partial, args, src, &sig.defaults.clone()));
        } else {
            let arg_vals: Vec<(Value, IrType)> =
                args.iter().map(|a| self.arg_value(a, src)).collect();
            if let Some(elem) = sig.variadic {
                // `params T[]`: pack overflow args into a fresh `T[]` (formal params
                // exclude the leading `this`).
                let formal = &sig.params[leading..];
                let packed = self.pack_variadic_args(formal, elem, arg_vals);
                call_args.extend(packed);
            } else {
                for (i, (v, ty)) in arg_vals.into_iter().enumerate() {
                    let pt = sig.params.get(leading + i).copied().unwrap_or(ty);
                    call_args.push(self.coerce(v, ty, pt));
                }
            }
        }
        // Hard assert (doc §5.4 / §7): the assembled operand count must exactly
        // match the (direct-call) signature's param count. A drift here would be
        // an ABI bug the LLVM verifier wouldn't necessarily catch on a typed
        // direct call, so fail loudly rather than emit a mis-arity call.
        assert_eq!(
            call_args.len(),
            sig.params.len(),
            "generic-method call arity mismatch for {}: {} args vs {} params",
            sig.full_name,
            call_args.len(),
            sig.params.len()
        );
        let r = self.fb.call(sig.full_name.clone(), call_args, sig.ret);
        Some((r, sig.ret))
    }

    /// RF-T2: the vtable base (the `[N x ptr]` array) reached from an object's
    /// `$header`. The header now ALWAYS points at a `%ClassVData = { i32 mType,
    /// [N x ptr] vtbl }` global, so the vtable slots are at field 1, shifted
    /// past the `{ i32, pad }` prefix. This ONE helper routes every virtual +
    /// interface dispatch through that shift so the three sites can never
    /// diverge (the slot-shift miscompile guard). Read `$header` via a RAW
    /// pointer-indexed GEP (offset 0) so it works even when `obj` is
    /// interface-typed (an interface has an EMPTY StructDef — `field_addr` would
    /// be invalid). The `VtableBase` inst is a struct-GEP into `%ClassVData`
    /// field 1 in the backend (LLVM computes the padded offset — no hand-rolled
    /// byte offset). Emitted inline at the dispatch use site, so the receiver
    /// dominates (R9 SSA-dominance: no cross-block hoist).
    fn load_vtable_base(&mut self, obj: Value) -> Value {
        let hdr_addr = self
            .fb
            .elem_addr(obj, IrType::Ptr, Value::int(0, IrType::I64));
        let hdr = self.fb.load(hdr_addr, IrType::Ptr);
        self.fb.vtable_base(hdr)
    }

    /// RF-T2: the runtime type-id from an object's `$header` — `%ClassVData`
    /// field 0 (`i32 mType`). The companion of [`Self::load_vtable_base`]; reads
    /// the header via the same raw offset-0 GEP, then `load_type_id` (a struct-
    /// GEP into `%ClassVData` field 0, loaded as i32). RF-T5 wires this into
    /// `recv.GetType()` (a heap-`Ref` receiver) — the dynamic type-id read.
    fn load_type_id(&mut self, obj: Value) -> Value {
        self.fb.load_type_id(obj)
    }

    /// Emit an interface dispatch on an already-evaluated body pointer
    /// (itables.md §5/§5.6 / §5 T6). `body_ptr` is the object pointer whose
    /// *static* type is the interface `iface_id`; `mname` names a method in
    /// `imethods[iface_id]`. The slot is globally fixed for `(interface, method)`
    /// (`iface_slot_base[iface] + midx`), so the concrete class is never needed:
    /// load the vtable from the object header, index the slot, `call_indirect`.
    /// The whole sequence is emitted inline in the current block (like a virtual
    /// call), so every value dominates its use trivially (no new block/phi).
    ///
    /// Shared by `lower_method_call`'s interface-receiver branch (`obj.M()` where
    /// `obj : Ref(iface)`) and the bare-call path: a sibling unqualified call
    /// inside a DEFAULT interface-method body (`A()` inside `I.D`'s body, where
    /// `this : Ref(iface)`) — the bare `A()` becomes an interface dispatch on
    /// `this`, NOT a direct call (an abstract sibling has no direct symbol).
    /// Returns `None` if `mname` isn't an interface slot of `iface_id`.
    /// N3: the interface-typed `foreach` plan for an interface id `iid`:
    /// `(owned, enumerator iface id, Result struct id, Ok disc, element type)`.
    /// `iid` is itself an enumerator when its itable has `GetNext() -> R` with
    /// `R` a payload enum whose `Ok` case carries exactly one payload (the
    /// `Result<T>` shape) — not owned; it is an enumerable when it has
    /// `GetEnumerator() -> Ref(E)` with `E` such an enumerator interface —
    /// owned (the loop frees it). `None` for any other interface.
    fn iface_enum_plan(&self, iid: StructId) -> Option<(bool, StructId, StructId, i64, IrType)> {
        let next_of = |id: StructId| -> Option<(StructId, i64, IrType)> {
            let (_, sig) = self.structs.imethods[id.0 as usize]
                .iter()
                .find(|(n, s)| n == "GetNext" && s.params.len() == 1)?;
            let IrType::Struct(rid) = sig.ret else {
                return None;
            };
            let (_, disc, ptys) = self
                .structs
                .enum_cases
                .get(&rid)?
                .iter()
                .find(|(n, _, _)| n == "Ok")?;
            match ptys.as_slice() {
                [t] => Some((rid, *disc, *t)),
                _ => None,
            }
        };
        if let Some((rid, disc, t)) = next_of(iid) {
            return Some((false, iid, rid, disc, t));
        }
        let (_, ge) = self.structs.imethods[iid.0 as usize]
            .iter()
            .find(|(n, s)| n == "GetEnumerator" && s.params.len() == 1)?;
        let IrType::Ref(eid) = ge.ret else {
            return None;
        };
        if !is_interface(self.structs, eid) {
            return None;
        }
        let (rid, disc, t) = next_of(eid)?;
        Some((true, eid, rid, disc, t))
    }

    fn emit_iface_dispatch(
        &mut self,
        body_ptr: Value,
        iface_id: StructId,
        mname: &str,
        arg_vals: Vec<(Value, IrType)>,
    ) -> Option<(Value, IrType)> {
        debug_assert!(
            matches!(self.structs.kinds[iface_id.0 as usize], StructKind::Interface),
            "emit_iface_dispatch on non-interface id {}",
            iface_id.0
        );
        let midx = self.structs.imethods[iface_id.0 as usize]
            .iter()
            .position(|(n, _)| n == mname)?;
        let sig = self.structs.imethods[iface_id.0 as usize][midx].1.clone();
        let base_slot = self.structs.iface_slot_base[&iface_id];
        let slot = base_slot + midx;
        // RF-T2: route through `load_vtable_base` (reads `$header`, struct-GEPs
        // `%ClassVData` field 1) so the slot index is relative to the vtable
        // array, not the ClassVData header. `body_ptr` may be interface-typed
        // (empty StructDef) — `load_vtable_base` uses a raw offset-0 GEP.
        let vtbl = self.load_vtable_base(body_ptr.clone());
        let slotp = self
            .fb
            .elem_addr(vtbl, IrType::Ptr, Value::int(slot as i128, IrType::I64));
        let fnptr = self.fb.load(slotp, IrType::Ptr);
        // `this`-leading; coerce each arg to the slot sig's param type
        // (params[0] is `this : Ref(iface_id)`; formals start at index 1).
        let mut call_args = vec![body_ptr];
        let mut pidx = 1;
        for (v, t) in arg_vals {
            let pt = sig.params.get(pidx).copied().unwrap_or(t);
            call_args.push(self.coerce(v, t, pt));
            pidx += 1;
        }
        let r = self.fb.call_indirect(fnptr, call_args, sig.ret);
        Some((r, sig.ret))
    }

    /// N6: the monomorph a generic-instantiation receiver `Box<int32>` (as in
    /// `Box<int32>.Make()`) names, if it is registered.
    fn generic_type_base(&self, base: &Expr, src: &str) -> Option<StructId> {
        let Expr::Generic { base: gb, args, .. } = base else {
            return None;
        };
        let Expr::Ident(n) = &**gb else {
            return None;
        };
        let argtys: Vec<IrType> = args.iter().map(|a| lower_ty_env(a, src, self.structs, self.env)).collect();
        match self.structs.ty_of(&mangle_generic(n.text(src), &argtys))? {
            IrType::Ref(id) | IrType::Struct(id) => Some(id),
            _ => None,
        }
    }

    fn lower_method_call(
        &mut self,
        base: &Expr,
        mname: &str,
        args: &[Expr],
        src: &str,
    ) -> (Value, IrType) {
        if let Some(r) = self.try_enum_method_call(base, mname, args, src) {
            return r;
        }
        // N12: `a.GetLength(d)` on a multi-dimensional array.
        if mname == "GetLength"
            && args.len() == 1
            && self.is_array_expr(base, src)
            && let Some(elem) = self.ptr_elem_of(base, src)
        {
            let (arr, _) = self.expr(base, src);
            let (dv, dt) = self.expr(&args[0], src);
            let dv = self.coerce(dv, dt, IrType::I64);
            let a = self.md_dim_addr(arr, elem, dv);
            return (self.fb.load(a, IrType::I64), IrType::I64);
        }
        // TA-3 fork (§3.7): the hot path is "no pending args" — a single O(args)
        // syntactic scan gates the whole two-phase machinery. When any arg is a
        // target-typed dot-form (`.(…)` / `.{ }` / `.Case[(…)]`), divert to the
        // pending-aware lowerer (which shares ONE phase-1 + ONE finish_args across
        // the base/static/instance sub-paths). Otherwise the existing eager path
        // below runs verbatim — byte-identical to pre-TA-3 — so the run/verify/
        // parser corpora (no pending args) are behavior-preserved.
        if args.iter().any(|a| arg_is_pending(a, src)) {
            return self.lower_method_call_pending(base, mname, args, src);
        }
        // Evaluate arguments once: their types drive overload selection, their
        // values feed whichever site resolves. (Static and instance sites are
        // mutually exclusive — a type name isn't a receiver and vice versa — so
        // there's no double-emit.)
        let arg_vals: Vec<(Value, IrType)> = args.iter().map(|a| self.arg_value(a, src)).collect();
        let arg_tys: Vec<IrType> = arg_vals.iter().map(|(_, t)| *t).collect();

        // `base.Method(args)`: a *direct* (non-virtual) call to the nearest base
        // class's implementation of `Method`, with the current `this` as receiver
        // — so an `override` can chain to the parent without re-dispatching to
        // itself. Walks up the `bases` chain from the enclosing type.
        if let Expr::Base(_) = base
            && let Some((slot, this_ty @ IrType::Ref(cur_id))) = self.this_slot.clone()
        {
            let mut bid = self.structs.bases[cur_id.0 as usize];
            while let Some(id) = bid {
                if let Some(sig) = self.structs.methods[id.0 as usize]
                    .get(mname)
                    .and_then(|cands| pick_overload_dflt(cands, &arg_tys, true))
                    .cloned()
                {
                    let this_v = self.fb.load(slot, this_ty);
                    let mut call_args = vec![this_v];
                    let given = arg_vals.len();
                    for (i, (v, t)) in arg_vals.into_iter().enumerate() {
                        let pt = sig.params.get(i + 1).copied().unwrap_or(t);
                        call_args.push(self.coerce(v, t, pt));
                    }
                    self.append_defaults(&sig, given, &mut call_args);
                    let r = self.fb.call(sig.full_name, call_args, sig.ret);
                    return (r, sig.ret);
                }
                bid = self.structs.bases[id.0 as usize];
            }
        }

        // Qualified static call `Type.Method(args)`: the base names a registered
        // type (not a local) — or (N6) a generic instantiation `Box<int32>`,
        // whose monomorph is the owner. `members: false` keeps only statics.
        if let Some(id) = self.generic_type_base(base, src).or_else(|| match base {
            Expr::Ident(s) if self.lookup(s.text(src)).is_none() => self
                .structs
                .by_name
                .get(s.text(src))
                .or_else(|| prim_struct_name(s.text(src)).and_then(|n| self.structs.by_name.get(n)))
                .copied(),
            // N15: a nested type named by its path, `Outer.Inner.M()`.
            Expr::Member { .. } => crate::scope::expr_path(base, src)
                .filter(|p| self.lookup(&p[0]).is_none())
                .and_then(|p| crate::scope::rn_path(&p))
                .and_then(|n| self.structs.by_name.raw(&n).copied()),
            _ => None,
        }) {
            if let Some(sig) = self.structs.methods[id.0 as usize]
                    .get(mname)
                    .and_then(|cands| pick_overload_dflt(cands, &arg_tys, false))
                    .cloned()
            {
                // FV-T6b: record inline-lambda arg param types from this
                // qualified-static HOF method's resolved sig.
                self.record_inline_lambda_sigs(&sig.param_fn_sigs, args);
                let mut call_args: Vec<Value> = if let Some(elem) = sig.variadic {
                    self.pack_variadic_args(&sig.params, elem, arg_vals.clone())
                } else {
                    arg_vals
                        .iter()
                        .cloned()
                        .enumerate()
                        .map(|(i, (v, t))| self.coerce(v, t, sig.params[i]))
                        .collect()
                };
                self.append_defaults(&sig, arg_vals.len(), &mut call_args);
                let r = self.fb.call(sig.full_name, call_args, sig.ret);
                return (r, sig.ret);
            }
        }
        // `recv.GetType()` (RF-T5) — the receiver's RUNTIME `Type` (reflection.md
        // §5.2 / §9 RF-T5). Beef makes `GetType` intrinsic/non-overridable, so
        // this special-case precedes generic instance overload resolution — UNLESS
        // the receiver's type declares its own `GetType` (the user-override gate:
        // then fall through to the normal instance path so the user method runs).
        // Nullary only (`GetType()` takes no args).
        if mname == "GetType"
            && args.is_empty()
            && let Some((recv, owner_id)) = self.struct_base(base, src)
            && !self.structs.methods[owner_id.0 as usize].contains_key("GetType")
        {
            // The corlib `Type` struct id → the result type (`Ref(Type)`), the
            // SAME typing `typeof` yields, so `.GetTypeId()`/`.GetName()` resolve
            // on the metatype. Absent only without corlib (typeof unreachable
            // there) → a null `Ptr` is harmless.
            let result_ty = self
                .structs
                .by_name
                .get("Type")
                .copied()
                .map_or(IrType::Ptr, IrType::Ref);
            match self.structs.kinds[owner_id.0 as usize] {
                // Heap class instance (`StructKind::Ref`): DYNAMIC lookup. Read the
                // runtime type-id from the object's `$header` (`%ClassVData.mType`,
                // RF-T2's `LoadTypeId`) — the ACTUAL object's type, not the static
                // receiver type — then index the in-module registry accessor
                // `__newbf_type_by_id` (RF-T4) for the matching `Type*`. `recv` is
                // the heap body pointer (already loaded by `struct_base`); it
                // dominates this use site (R9-safe — emitted inline here).
                StructKind::Ref => {
                    let id = self.load_type_id(recv);
                    let t = self.fb.call("__newbf_type_by_id", vec![id], result_ty);
                    return (t, result_ty);
                }
                // Value struct (no `$header` to read): the runtime type IS the
                // static type, known at compile time — `typeof(static type)` =
                // `GlobalAddr` of its Type global (a v1 simplification vs Beef's
                // runtime null; reflection.md §10). No `LoadTypeId`.
                StructKind::Value => {
                    let g = type_global_name(&self.structs.prefixes[owner_id.0 as usize]);
                    return (self.fb.global_addr(g), result_ty);
                }
                // An interface-typed receiver falls through to normal dispatch
                // (an interface that declares `GetType` resolves as a slot).
                StructKind::Interface => {}
            }
        }
        // Interface dispatch (IT-T5, itables.md §5/§5.6). A SEPARATE branch that
        // MUST come BEFORE the methods-keyed block below: an abstract interface
        // method is recorded in `imethods` but NOT in `methods` (it has no body),
        // so the methods-keyed `pick_overload` would fail and the call would fall
        // to the undef catch-all. Here the receiver's *static* type is an
        // interface (`struct_base` yields `(body_ptr, owner_id)` with
        // `kinds[owner_id] == Interface`, since IT-T1 makes interface types
        // `Ref(iface_id)` and `struct_base`'s `Ref` arm returns `(body, id)`
        // regardless of class-ness — see IT-T4). The slot is globally fixed for
        // `(interface, method)` (IT-T3's `iface_slot_base[iface] + midx`), so the
        // concrete class is never needed: load the vtable from the object header,
        // index the slot, and `call_indirect`. The whole sequence is emitted
        // inline in the current block (like the existing virtual call), so every
        // value dominates its use trivially (no new block, no phi — R8-safe).
        if let Some((body_ptr, owner_id)) = self.struct_base(base, src)
            && matches!(self.structs.kinds[owner_id.0 as usize], StructKind::Interface)
            && let Some(r) = self.emit_iface_dispatch(body_ptr, owner_id, mname, arg_vals.clone())
        {
            return r;
        }
        // Instance call `obj.Method(args)` / `this.Method(args)`. `members: true`
        // admits instance overloads (matched past `this`) and statics.
        if let Some((body_ptr, owner_id)) = self.struct_base(base, src)
            && let Some(sig) = self.structs.methods[owner_id.0 as usize]
                .get(mname)
                .and_then(|cands| pick_overload_dflt(cands, &arg_tys, true))
                .cloned()
        {
            let given = arg_vals.len();
            // FV-T6b: record any inline-lambda arg's param types from the
            // resolved sig (a non-generic HOF instance method, e.g.
            // `scaled.Filter(x => x > 15)`). The lambda's value was already
            // lowered above; this only feeds the emit pass.
            self.record_inline_lambda_sigs(&sig.param_fn_sigs, args);
            let mut call_args = Vec::new();
            if sig.is_instance {
                call_args.push(body_ptr.clone());
            }
            if let Some(elem) = sig.variadic {
                // Pack overflow args into a `T[]` (formal params exclude `this`).
                let formal = if sig.is_instance {
                    &sig.params[1..]
                } else {
                    &sig.params[..]
                };
                let packed = self.pack_variadic_args(formal, elem, arg_vals);
                call_args.extend(packed);
            } else {
                let mut pidx = if sig.is_instance { 1 } else { 0 };
                for (v, t) in arg_vals {
                    let pt = sig.params.get(pidx).copied().unwrap_or(t);
                    call_args.push(self.coerce(v, t, pt));
                    pidx += 1;
                }
                self.append_defaults(&sig, given, &mut call_args);
            }
            // Virtual dispatch: if the method occupies a vtable slot on the
            // receiver's static type, call through the object's `$header` vtable
            // (the runtime type) so an override runs; else a direct call. RF-T2:
            // route through `load_vtable_base` (struct-GEP `%ClassVData` field 1)
            // so the slot index is relative to the vtable array, not the header.
            if sig.is_instance
                && let Some(&slot) = self.structs.vslots[owner_id.0 as usize].get(mname)
            {
                let vtbl = self.load_vtable_base(body_ptr);
                let slotp =
                    self.fb
                        .elem_addr(vtbl, IrType::Ptr, Value::int(slot as i128, IrType::I64));
                let fnptr = self.fb.load(slotp, IrType::Ptr);
                let r = self.fb.call_indirect(fnptr, call_args, sig.ret);
                return (r, sig.ret);
            }
            let r = self.fb.call(sig.full_name, call_args, sig.ret);
            return (r, sig.ret);
        }
        if let Some(r) = self.lower_builtin_receiver_call(base, mname, &arg_vals, src) {
            return r;
        }
        if let Some(r) = self.try_extension_call(base, mname, &arg_vals, src) {
            return r;
        }
        // N8: `o.mOp(a, b)` / `Type.sOp(a)` — no method of that name, but a
        // `function R(P)` field: load the code pointer and call through it.
        // (Only for a place-like receiver, which loading again can't change.)
        if let Some(Some((ret, ptys))) = self.structs.field_fn_sigs.get(mname).cloned()
            && ptys.len() == arg_vals.len()
            && is_place_like(base)
        {
            let member = Expr::Member {
                span: base.span(),
                base: Box::new(base.clone()),
                name: field_name_span(base, mname, src),
                conditional: false,
            };
            let (fp, _) = self.expr(&member, src);
            // Uniform `code(target, args…)`; a field's code pointer has no
            // target (see the bare-name field call).
            let mut call_args = vec![Value::Const(Const::Null)];
            for ((v, t), &p) in arg_vals.into_iter().zip(&ptys) {
                call_args.push(self.coerce(v, t, p));
            }
            let r = self.fb.call_indirect(fp, call_args, ret);
            return (r, ret);
        }
        // Unresolved — arguments were already evaluated for their effects.
        // N7: a diagnostic, never a silent `undef`.
        let sp = base.span();
        let line = src.get(..sp.lo as usize).map_or(0, |p| p.matches('\n').count() + 1);
        let recv = src.get(sp.lo as usize..sp.hi as usize).unwrap_or("?");
        let msg = format!(
            "{}:{line}: error: no method `{mname}` matching these arguments on `{recv}` (in `{}`)",
            self.file_name,
            self.fb.name()
        );
        LOWER_DIAGS.with(|d| d.borrow_mut().push(msg));
        (undef(IrType::I64), IrType::I64)
    }

    /// N11: `recv.M(args)` where `M` is an extension method
    /// (`static R M(this T self, …)`). The receiver's type must be `T`; a
    /// `this ref T` takes the receiver's address, and a `T*` receiver passes
    /// its pointer (Beef dereferences a pointer receiver).
    fn try_extension_call(
        &mut self,
        base: &Expr,
        mname: &str,
        arg_vals: &[(Value, IrType)],
        src: &str,
    ) -> Option<(Value, IrType)> {
        let cands = self.structs.ext_methods.get(mname)?.clone();
        // The receiver as a place (its address and value type), if it is one.
        let place = self.lvalue(base, src);
        let pointee = self.ptr_elem_of(base, src);
        let arg_tys: Vec<IrType> = arg_vals.iter().map(|(_, t)| *t).collect();
        for (sig, recv_ty, by_ref) in cands {
            let mut tys = vec![if by_ref { IrType::Ptr } else { recv_ty }];
            tys.extend(arg_tys.iter().copied());
            if pick_overload_dflt(std::slice::from_ref(&sig), &tys, false).is_none() {
                continue;
            }
            let recv = if by_ref {
                match &place {
                    Some((addr, ty)) if *ty == recv_ty => addr.clone(),
                    Some((addr, IrType::Ptr)) if pointee == Some(recv_ty) => {
                        self.fb.load(addr.clone(), IrType::Ptr)
                    }
                    _ => continue,
                }
            } else {
                match &place {
                    Some((addr, ty)) if *ty == recv_ty => self.fb.load(addr.clone(), recv_ty),
                    Some((addr, IrType::Ptr)) if pointee == Some(recv_ty) => {
                        let p = self.fb.load(addr.clone(), IrType::Ptr);
                        self.fb.load(p, recv_ty)
                    }
                    Some(_) => continue,
                    None => {
                        let (v, t) = self.expr(base, src);
                        if t != recv_ty {
                            continue;
                        }
                        v
                    }
                }
            };
            let mut call_args = vec![recv];
            for (i, (v, t)) in arg_vals.iter().cloned().enumerate() {
                let pt = sig.params.get(i + 1).copied().unwrap_or(t);
                call_args.push(self.coerce(v, t, pt));
            }
            self.append_defaults(&sig, arg_vals.len() + 1, &mut call_args);
            let r = self.fb.call(sig.full_name.clone(), call_args, sig.ret);
            return Some((r, sig.ret));
        }
        None
    }

    /// N7: methods on a receiver that has no method table of its own.
    /// - A primitive (`x.GetHashCode()`, `n.ToString(s)`): the corlib's
    ///   primitive struct (`Int32`, `Int64`, `Float`, `Boolean`, …, as upstream
    ///   names them) declares `public static R M(int32 self, …)`; the call
    ///   passes the receiver value as `self`.
    /// - A class instance without its own `GetHashCode` / `Equals` gets
    ///   Object's defaults: the reference's address, and reference equality.
    fn lower_builtin_receiver_call(
        &mut self,
        base: &Expr,
        mname: &str,
        arg_vals: &[(Value, IrType)],
        src: &str,
    ) -> Option<(Value, IrType)> {
        if let Some((body_ptr, owner_id)) = self.struct_base(base, src) {
            if !matches!(self.structs.kinds[owner_id.0 as usize], StructKind::Ref) {
                return None;
            }
            return match (mname, arg_vals) {
                ("GetHashCode", []) => {
                    let h = self.coerce(body_ptr, IrType::Ptr, IrType::I64);
                    Some((h, IrType::I64))
                }
                ("Equals", [(o, ot)]) if matches!(ot, IrType::Ref(_) | IrType::Ptr) => {
                    let o = self.coerce(o.clone(), *ot, IrType::Ptr);
                    let a = self.coerce(body_ptr, IrType::Ptr, IrType::Ptr);
                    Some((self.fb.cmp(CmpPred::Eq, a, o), IrType::Bool))
                }
                _ => None,
            };
        }
        let (rv, rt) = self.expr(base, src);
        let sname = match rt {
            IrType::Bool => "Boolean",
            IrType::Float { bits: 32 } => "Float",
            IrType::Float { .. } => "Double",
            IrType::Int { bits: 8, signed: true } => "Int8",
            IrType::Int { bits: 8, signed: false } => "UInt8",
            IrType::Int { bits: 16, signed: true } => "Int16",
            IrType::Int { bits: 16, signed: false } => "UInt16",
            IrType::Int { bits: 32, signed: true } => "Int32",
            IrType::Int { bits: 32, signed: false } => "UInt32",
            IrType::Int { signed: true, .. } => "Int64",
            IrType::Int { signed: false, .. } => "UInt64",
            _ => return None,
        };
        let id = *self.structs.by_name.get(sname)?;
        let mut tys = vec![rt];
        tys.extend(arg_vals.iter().map(|(_, t)| *t));
        let sig = self.structs.methods[id.0 as usize]
            .get(mname)
            .and_then(|c| pick_overload(c, &tys, false))
            .cloned()?;
        let mut call_args = vec![self.coerce(rv, rt, sig.params[0])];
        for (i, (v, t)) in arg_vals.iter().enumerate() {
            let pt = sig.params.get(i + 1).copied().unwrap_or(*t);
            call_args.push(self.coerce(v.clone(), *t, pt));
        }
        let r = self.fb.call(sig.full_name, call_args, sig.ret);
        Some((r, sig.ret))
    }

    /// The `has_pending` fork of [`Self::lower_method_call`] (TA-3, §3.1/§3.8 #1):
    /// the call has at least one target-typed dot-form arg (`.(…)` / `.{ }` /
    /// `.Case[(…)]`) whose `IrType` is the formal param's, only known after
    /// overload resolution.
    ///
    /// **Two-phase, single emission (the crux):**
    /// - [`Self::lower_args_phase1`] runs **exactly once** at the top: it lowers
    ///   every *concrete* arg eagerly in source order into a sparse `partial`
    ///   cache (a `None` hole at each pending slot) and builds the sparse `shapes`
    ///   vector. The base/static/instance sub-paths all **share** this one cache +
    ///   shape vector — a pending arg is never lowered during a non-taken
    ///   sub-path's resolution probe (`pick_overload_partial` only reads `shapes`).
    /// - The resolving sub-path then calls [`Self::finish_args`] **exactly once**:
    ///   it walks `0..n` in source order, takes each concrete slot's cached value
    ///   (coerced to its resolved param) and lowers each pending slot NOW against
    ///   its resolved param type, then packs variadics. So each pending arg is
    ///   constructed exactly once (no double-emit) and the receiver `this` is
    ///   prepended exactly as the eager path does.
    ///
    /// **Ordering rule (§3.1, correctness blocker #1):** concrete args emit in
    /// Phase 1 in source order; pending args emit in Phase 2 in source order. The
    /// only observable reorder vs the eager path is that a pending arg's
    /// construction side effects are observed AFTER all concrete args of the same
    /// call (a documented caveat — `targ_eval_order.bf` pins the concrete-args
    /// guarantee). We do NOT claim full eval-order equivalence.
    ///
    /// **SSA dominance (§5.4, blocker #3):** every value (Phase-1 concrete and
    /// Phase-2 pending constructions alike) is emitted into the *current* block —
    /// the constructors (`construct_value_struct` / `build_enum_value` /
    /// `lower_initializer`) only alloca/store/call in place, never branch — so the
    /// fully-assembled `call_args` all dominate the single terminal `call`. For a
    /// null-conditional `a?.M(.(…))` the current block is the `nonnull` block
    /// (`lower_conditional_call` switched into it before calling here), which
    /// dominates the call, so the pending construction stays on the non-null path.
    fn lower_method_call_pending(
        &mut self,
        base: &Expr,
        mname: &str,
        args: &[Expr],
        src: &str,
    ) -> (Value, IrType) {
        // Phase 1 — ONCE. Concrete args lowered in source order into holes; the
        // sparse `shapes` drive resolution across ALL three sub-paths below.
        let (partial, shapes) = self.lower_args_phase1(args, src);
        // `self.structs` is a shared `&'a StructTable` (lifetime independent of
        // `self`), so copying the reference lets resolution read it without
        // holding a `self` borrow across the later `&mut self` `finish_args` call.
        let structs: &StructTable = self.structs;

        // `base.Method(args)`: a direct (non-virtual) call to the nearest base
        // class's `Method`, with the current `this`. Mirrors the eager base path,
        // but resolves with the shared shapes and emits the final args via
        // `finish_args` (pending slots lowered against the resolved param types).
        if let Expr::Base(_) = base
            && let Some((slot, this_ty @ IrType::Ref(cur_id))) = self.this_slot.clone()
        {
            let mut bid = structs.bases[cur_id.0 as usize];
            while let Some(id) = bid {
                let sig = structs.methods[id.0 as usize]
                    .get(mname)
                    .and_then(|cands| pick_overload_partial(cands, &shapes, true, structs))
                    .cloned();
                if let Some(sig) = sig {
                    let this_v = self.fb.load(slot, this_ty);
                    // Instance method: formal params exclude the leading `this`.
                    let formal: Vec<IrType> = sig.params[1..].to_vec();
                    let mut call_args = vec![this_v];
                    self.arg_enum_hints = self.enum_hints_of(&sig.full_name);
                    call_args.extend(self.finish_args(&formal, sig.variadic, partial, args, src, &sig.defaults.clone()));
                    let r = self.fb.call(sig.full_name, call_args, sig.ret);
                    return (r, sig.ret);
                }
                bid = structs.bases[id.0 as usize];
            }
        }

        // Qualified static call `Type.Method(args)`: the base names a registered
        // type (not a local), or (N6) a generic instantiation `Box<int32>`.
        // `members: false` keeps only static overloads.
        if let Some(id) = self.generic_type_base(base, src).or_else(|| match base {
            Expr::Ident(s) if self.lookup(s.text(src)).is_none() => structs.by_name.get(s.text(src)).copied(),
            _ => None,
        }) {
            {
                let sig = structs.methods[id.0 as usize]
                    .get(mname)
                    .and_then(|cands| pick_overload_partial(cands, &shapes, false, structs))
                    .cloned();
                if let Some(sig) = sig {
                    // Static method: formals are the whole param list (no `this`).
                    let formal: Vec<IrType> = sig.params.clone();
                    self.arg_enum_hints = self.enum_hints_of(&sig.full_name);
                    let call_args = self.finish_args(&formal, sig.variadic, partial, args, src, &sig.defaults.clone());
                    let r = self.fb.call(sig.full_name, call_args, sig.ret);
                    return (r, sig.ret);
                }
            }
        }

        // Instance call `obj.Method(args)` / `this.Method(args)`. `members: true`
        // admits instance overloads (matched past `this`) and statics. (Interface
        // dispatch with a pending arg is out of the first slice — an abstract
        // interface method has no body to target against here; such a call falls
        // through to the unresolved diagnostic below rather than mis-dispatching.)
        if let Some((body_ptr, owner_id)) = self.struct_base(base, src) {
            let sig = structs.methods[owner_id.0 as usize]
                .get(mname)
                .and_then(|cands| pick_overload_partial(cands, &shapes, true, structs))
                .cloned();
            if let Some(sig) = sig {
                // Formals exclude `this` for an instance method; a static method
                // reached through an instance receiver takes the whole list.
                let formal: Vec<IrType> = if sig.is_instance {
                    sig.params[1..].to_vec()
                } else {
                    sig.params.clone()
                };
                let mut call_args = Vec::new();
                if sig.is_instance {
                    call_args.push(body_ptr.clone());
                }
                self.arg_enum_hints = self.enum_hints_of(&sig.full_name);
                call_args.extend(self.finish_args(&formal, sig.variadic, partial, args, src, &sig.defaults.clone()));
                // Virtual dispatch through the object's vtable when the method
                // occupies a slot on the receiver's static type; else a direct
                // call. RF-T2: route through `load_vtable_base` (struct-GEP
                // `%ClassVData` field 1) — the slot-shift fix.
                if sig.is_instance
                    && let Some(&vslot) = structs.vslots[owner_id.0 as usize].get(mname)
                {
                    let vtbl = self.load_vtable_base(body_ptr);
                    let slotp = self.fb.elem_addr(
                        vtbl,
                        IrType::Ptr,
                        Value::int(vslot as i128, IrType::I64),
                    );
                    let fnptr = self.fb.load(slotp, IrType::Ptr);
                    let r = self.fb.call_indirect(fnptr, call_args, sig.ret);
                    return (r, sig.ret);
                }
                let r = self.fb.call(sig.full_name, call_args, sig.ret);
                return (r, sig.ret);
            }
        }
        // Unresolved — concrete args were already evaluated for their effects in
        // Phase 1 (matching the eager path's "args already evaluated" behavior).
        (undef(IrType::I64), IrType::I64)
    }

    /// The `has_pending` fork of the bare-name / free-fn / local-fn / fn-value
    /// call path (TA-4, §3.8 #2): a call `name(args)` (callee an `Ident`) with at
    /// least one target-typed dot-form arg whose `IrType` is the resolved
    /// signature's param type. Mirrors the eager `Expr::Ident`-callee sub-paths but
    /// back-fills each pending arg against the known signature:
    ///
    /// - **Local (nested) fn** (`local_fns`) and **fn-value/fn-ptr local**
    ///   (`fn_sigs`): the param types `ptys[i]` are fully known up front, so
    ///   `finish_args(ptys, …)` lowers each pending slot NOW against `ptys[i]`
    ///   (these forms are never `params T[]`, so `variadic = None`).
    /// - **Same-type overload** (`self.methods`): resolve with the shape gate via
    ///   `pick_overload_partial`, then emit via `finish_args` against the chosen
    ///   sig's params (these are `this`-less candidates — statics / free fns, so
    ///   `formal = &sig.params[..]`; variadic-aware).
    /// - **Unresolved external** (Win32/CRT): there is NO signature to target a
    ///   pending arg against, so a pending arg to such a call cannot be
    ///   target-typed — a DIAGNOSED error (§6 "Unresolved external"). With no
    ///   diagnostic sink in this lowerer we recover cleanly: concrete args were
    ///   already evaluated for effect in Phase 1; each remaining pending arg is
    ///   evaluated FOR EFFECT (its sub-expressions' side effects run, exactly as an
    ///   eager unresolved-external arg would) — never a silent `undef` operand into
    ///   the call. The sibling-interface-dispatch path (a bare call inside an
    ///   interface default body) is intentionally NOT taken here: an abstract
    ///   interface method has no concrete body to target a pending arg against
    ///   (mirroring `lower_method_call_pending`'s interface-out-of-first-slice
    ///   stance), so such a call falls through to this external recovery.
    ///
    /// Single Phase-1 + single `finish_args` (each runs once), all emission in the
    /// current block, so the assembled `call_args` dominate the terminal call.
    fn lower_ident_call_pending(
        &mut self,
        callee: Option<&Expr>,
        name: &str,
        args: &[Expr],
        src: &str,
    ) -> (Value, IrType) {
        // Phase 1 — ONCE. Concrete args lowered in source order into holes; the
        // sparse `shapes` drive overload resolution (only the overload sub-path
        // reads them; the local-fn / fn-value sub-paths key on `name` directly).
        let (partial, shapes) = self.lower_args_phase1(args, src);

        // A local (nested) function in scope → a direct call to its emitted
        // `$localfn{N}` symbol; pending args back-fill against its known `ptys`.
        if let Some((sym, ret, ptys, envv)) = self.local_fns.get(name).cloned() {
            let mut call_args = vec![envv];
            call_args.extend(self.finish_args(&ptys, None, partial, args, src, &[]));
            return (self.fb.call(sym, call_args, ret), ret);
        }

        // A function-value local/param (`function R(P) f`): `f(args)` loads the
        // `$Func` value's `code`/`target` and `call_indirect`s; pending args
        // back-fill against the fn-value's known `ptys`. `$self` (the env or null)
        // is always operand 0 (no closure-ness branch — see the eager path).
        if let Some((ret, ptys)) = self.fn_sigs.get(name).cloned()
            && let Some((slot, _)) = self.lookup(name)
        {
            let fid = self.structs.func_struct;
            let code = {
                let a = self.fb.field_addr(slot.clone(), fid, 0);
                self.fb.load(a, IrType::Ptr)
            };
            let target = {
                let a = self.fb.field_addr(slot, fid, 1);
                self.fb.load(a, IrType::Ptr)
            };
            let mut call_args: Vec<Value> = vec![target];
            call_args.extend(self.finish_args(&ptys, None, partial, args, src, &[]));
            debug_assert_eq!(
                call_args.len(),
                ptys.len() + 1,
                "function-value pending-call arity drift for `{name}`: {} args vs {} params + $self",
                call_args.len(),
                ptys.len()
            );
            return (self.fb.call_indirect(code, call_args, ret), ret);
        }

        // Same-type overload (statics / free fns — `this`-less candidates). Resolve
        // with the shape gate, then emit via `finish_args` against the chosen sig's
        // params (no `this` to slice off; variadic-aware).
        let structs: &StructTable = self.structs;
        let resolved = self
            .methods
            .get(name)
            .and_then(|cands| pick_overload_partial(cands, &shapes, false, structs))
            .cloned();
        if let Some(sig) = resolved {
            let formal: Vec<IrType> = sig.params.clone();
            self.arg_enum_hints = self.enum_hints_of(&sig.full_name);
            let call_args = self.finish_args(&formal, sig.variadic, partial, args, src, &sig.defaults.clone());
            let r = self.fb.call(sig.full_name, call_args, sig.ret);
            return (r, sig.ret);
        }

        // Unresolved external — no signature to target a pending arg against
        // (§6). Concrete args already ran for effect in Phase 1; evaluate each
        // remaining pending arg FOR EFFECT (no target type ⇒ `lower_arg_targeted`
        // would decline anyway), so its side effects still happen, then default the
        // result to i64. This is the clean recovery for a pending-arg-to-external
        // call — never a silent `undef` operand.
        for (a, slot) in args.iter().zip(&partial) {
            if slot.is_none() {
                // A pending dot-form with no resolved param type: evaluate it for
                // its side effects (it can't be target-typed, so the result is
                // discarded — not passed as an operand).
                let _ = self.expr(a, src);
            }
        }
        // N12: as in the eager path, an unresolved bare call is a diagnostic.
        if let Some(Expr::Ident(s)) = callee {
            self.diag_at(*s, src, &unknown_call_msg(name, self.methods.contains_key(name)));
        }
        (zero_of(IrType::I64), IrType::I64)
    }

    fn assign(&mut self, op: AssignOp, target: &Expr, value: &Expr, src: &str) -> (Value, IrType) {
        // N13: `a?.F = v` does nothing (the value is not evaluated) when `a`
        // is null. The base is read twice, so only a plain name or field path.
        if let Expr::Member { span, base, name, conditional: true } = target
            && is_plain_path(base)
        {
            let (bv, bt) = self.expr(base, src);
            if bt.is_pointer() || matches!(bt, IrType::Ref(_)) {
                let set_b = self.fb.create_block("ncs.set");
                let join_b = self.fb.create_block("ncs.join");
                let nonnull = self.fb.cmp(CmpPred::Ne, bv, Value::Const(Const::Null));
                self.fb.cond_br(nonnull, set_b, join_b);
                self.switch(set_b);
                let plain = Expr::Member { span: *span, base: base.clone(), name: *name, conditional: false };
                let _ = self.assign(op, &plain, value, src);
                self.fb.br(join_b);
                self.switch(join_b);
                return (Value::Const(Const::Undef(IrType::Void)), IrType::Void);
            }
        }
        // N4: `Prop = v` by bare name inside the type means `this.Prop = v`.
        if let Expr::Ident(s) = target
            && matches!(self.bare_member(s.text(src)), Some(BareName::Property))
        {
            return self.assign(op, &implicit_this_member(*s), value, src);
        }
        // N4/DE-T3: `e += f` / `e -= f` on an `event` field → the hand-emitted
        // `Multicast.Add` / `Multicast.Remove` through the field's ADDRESS (the
        // event is mutated in place, never copied).
        if matches!(op, AssignOp::Add | AssignOp::Sub)
            && let Some(sig) = self.event_sig(target, src)
        {
            return self.lower_event_subscribe(op, target, value, sig, src);
        }
        // Plain `=` to a known place: resolve the place first so the RHS can be
        // target-typed against it (`.(args)`/`.Case`/`.{ }`/tuple construct
        // against the field/local type, exactly as a typed local-init does).
        if matches!(op, AssignOp::Assign)
            && let Some((slot, ty)) = self.lvalue(target, src)
        {
            let hint = self.enum_of_expr(target, src);
            let (rhs, rhs_ty) = self
                .lower_arg_targeted(ty, value, src)
                .unwrap_or_else(|| self.expr_enum_hinted(value, hint.as_deref(), src));
            let rhs = self.coerce(rhs, rhs_ty, ty);
            self.fb.store(slot, rhs.clone());
            return (rhs, ty);
        }
        let (rhs, rhs_ty) = self.expr(value, src);
        // Resolve the target to a place (local slot or struct field). The
        // stored value takes the place's type so later loads stay consistent.
        if let Some((slot, ty)) = self.lvalue(target, src) {
            let rhs = self.coerce(rhs, rhs_ty, ty);
            // `a ??= b`: store `b` only when `a` is currently null; the result is
            // the final value of `a`. (`b` is eagerly evaluated, as with the other
            // compound forms.) Only the local/field slot path is handled here.
            if matches!(op, AssignOp::NullCoalesce) {
                let cur = self.fb.load(slot.clone(), ty);
                // N13: an empty `Nullable<T>` is "null".
                let is_null = if nullable_inner(self.structs, ty).is_some() {
                    let (has, _) = self.nullable_parts(cur.clone(), ty);
                    self.fb.cmp(CmpPred::Eq, has, Value::bool(false))
                } else {
                    self.fb.cmp(CmpPred::Eq, cur.clone(), zero_of(ty))
                };
                let from = self.fb.current_block();
                let assign_b = self.fb.create_block("nca.assign");
                let join_b = self.fb.create_block("nca.join");
                self.fb.cond_br(is_null, assign_b, join_b);
                self.switch(assign_b);
                self.fb.store(slot.clone(), rhs.clone());
                self.fb.br(join_b);
                self.switch(join_b);
                let r = self.fb.phi(vec![(from, cur), (assign_b, rhs)], ty);
                return (r, ty);
            }
            let stored = match compound_op(op) {
                Some(astbin) => {
                    let cur = self.fb.load(slot.clone(), ty);
                    // A struct/class `v op= w` uses the `operator op` overload if
                    // defined; scalars take the numeric `arith` path.
                    if matches!(ty, IrType::Struct(_) | IrType::Ref(_))
                        && let Some(sym) = operator_symbol(astbin)
                        && let Some((res, _)) =
                            self.try_operator_overload(sym, cur.clone(), ty, rhs.clone(), ty)
                    {
                        res
                    } else {
                        self.arith(astbin, cur, rhs, ty)
                    }
                }
                None => rhs, // plain `=`
            };
            self.fb.store(slot, stored.clone());
            return (stored, ty);
        }
        // Indexer assignment `obj[i] = v` → `set_this(obj, i, v)`.
        if matches!(op, AssignOp::Assign)
            && let Expr::Index { base, args, .. } = target
            && let Some(r) = self.try_indexer_set(base, args, rhs.clone(), rhs_ty, src)
        {
            return r;
        }
        // Compound indexer assignment `obj[i] op= v` → set the combined value.
        if let Some(astbin) = compound_op(op)
            && let Expr::Index { base, args, .. } = target
            && let Some(r) = self.try_indexer_compound(astbin, base, args, rhs.clone(), rhs_ty, src)
        {
            return r;
        }
        // Plain `obj.X = v` where `X` is not a field but a computed property
        // with a `set_X` accessor: lower to `set_X(receiver, v)`. Compound
        // assignments (`+=` etc.) don't take this path (no read-back yet).
        if matches!(op, AssignOp::Assign)
            && let Expr::Member { base, name, .. } = target
            && let Some((body_ptr, owner)) = self.struct_base(base, src)
            && let Some(setter) = self.structs.methods[owner.0 as usize]
                .get(&format!("set_{}", name.text(src)))
                .and_then(|cands| pick_overload(cands, &[rhs_ty], true))
                .cloned()
        {
            let pty = *setter.params.last().unwrap();
            let val = self.coerce(rhs, rhs_ty, pty);
            self.fb
                .call(setter.full_name, vec![body_ptr, val.clone()], IrType::Void);
            return (val, pty);
        }
        // Compound assignment on a property: `obj.X op= v` lowers to
        // `set_X(obj, get_X(obj) op v)` (reusing the receiver pointer once). Plain `=`
        // is handled by the setter block above; this fires only for `+=`, `-=`, etc.
        if let Some(astbin) = compound_op(op)
            && let Expr::Member { base, name, .. } = target
            && let Some((body_ptr, owner)) = self.struct_base(base, src)
        {
            let prop = name.text(src);
            let getter = self.structs.methods[owner.0 as usize]
                .get(&format!("get_{prop}"))
                .and_then(|c| pick_overload(c, &[], true))
                .cloned();
            if let Some(getter) = getter {
                let pty = getter.ret;
                let setter = self.structs.methods[owner.0 as usize]
                    .get(&format!("set_{prop}"))
                    .and_then(|c| pick_overload(c, &[pty], true))
                    .cloned();
                if let Some(setter) = setter {
                    let cur = self.fb.call(getter.full_name, vec![body_ptr.clone()], pty);
                    let v = self.coerce(rhs, rhs_ty, pty);
                    let combined = if matches!(pty, IrType::Struct(_) | IrType::Ref(_))
                        && let Some(sym) = operator_symbol(astbin)
                        && let Some((res, _)) =
                            self.try_operator_overload(sym, cur.clone(), pty, v.clone(), pty)
                    {
                        res
                    } else {
                        self.arith(astbin, cur, v, pty)
                    };
                    self.fb.call(
                        setter.full_name,
                        vec![body_ptr, combined.clone()],
                        IrType::Void,
                    );
                    return (combined, pty);
                }
            }
        }
        // N7: an assignment target that resolved to no place is an error —
        // never silently dropped.
        self.unassignable(target, src);
        (rhs, rhs_ty)
    }

    /// N7: diagnose an assignment / `++` / `--` target that is not a place
    /// this lowerer can store to (an unresolved name, or a form not lowered).
    fn unassignable(&mut self, target: &Expr, src: &str) {
        if let Expr::Ident(s) = target {
            if matches!(s.text(src), "default" | "?") || self.names_a_type(s.text(src)) {
                return;
            }
            self.unresolved_name(*s, src);
            return;
        }
        let sp = target.span();
        let line = src.get(..sp.lo as usize).map_or(0, |p| p.matches('\n').count() + 1);
        let text = src.get(sp.lo as usize..sp.hi as usize).unwrap_or("?");
        let msg = format!(
            "{}:{line}: error: cannot assign to `{text}`: not a storable place (in `{}`)",
            self.file_name,
            self.fb.name()
        );
        LOWER_DIAGS.with(|d| d.borrow_mut().push(msg));
    }

    /// Lower `++`/`--` against a local lvalue: load, add/sub one, store. `pre`
    /// selects the prefix form (result is the *new* value) over postfix (the
    /// *old* value). On a non-local operand (a field/index — not lowered yet)
    /// it just evaluates the operand for its value, emitting no store.
    fn incdec(&mut self, operand: &Expr, delta: i128, pre: bool, src: &str) -> (Value, IrType) {
        // N11: `obj.Prop++` → `set_Prop(obj, get_Prop(obj) + 1)`.
        if let Expr::Member { base, name, .. } = operand
            && self.lvalue(operand, src).is_none()
            && let Some((body, owner)) = self.struct_base(base, src)
        {
            let prop = name.text(src);
            let getter = self.structs.methods[owner.0 as usize]
                .get(&format!("get_{prop}"))
                .and_then(|c| pick_overload(c, &[], true))
                .cloned();
            if let Some(getter) = getter {
                let ty = getter.ret;
                let setter = self.structs.methods[owner.0 as usize]
                    .get(&format!("set_{prop}"))
                    .and_then(|c| pick_overload(c, &[ty], true))
                    .cloned();
                if let Some(setter) = setter
                    && (ty.is_int() || ty.is_float())
                {
                    let cur = self.fb.call(getter.full_name, vec![body.clone()], ty);
                    let (op, one) = if ty.is_float() {
                        (IrBin::FAdd, Value::float(delta as f64, ty))
                    } else {
                        (IrBin::Add, Value::int(delta, ty))
                    };
                    let next = self.fb.bin(op, cur.clone(), one, ty);
                    self.fb.call(setter.full_name, vec![body, next.clone()], IrType::Void);
                    return (if pre { next } else { cur }, ty);
                }
            }
        }
        if let Some((slot, ty)) = self.lvalue(operand, src) {
            let cur = self.fb.load(slot.clone(), ty);
            let (op, one) = if ty.is_float() {
                (IrBin::FAdd, Value::float(delta as f64, ty))
            } else {
                (IrBin::Add, Value::int(delta, ty))
            };
            let next = self.fb.bin(op, cur.clone(), one, ty);
            self.fb.store(slot, next.clone());
            return (if pre { next } else { cur }, ty);
        }
        self.unassignable(operand, src);
        self.expr(operand, src)
    }

    /// Coerce a value to `i1`: comparisons already are; otherwise `!= 0`.
    fn coerce_bool(&mut self, v: Value, ty: IrType) -> Value {
        if ty == IrType::Bool {
            v
        } else {
            self.fb.cmp(CmpPred::Ne, v, zero_of(ty))
        }
    }

    /// Convert `v` (currently of type `from`) to type `to`, emitting the
    /// appropriate IR cast. Keeps the IR well-typed at every use site; when no
    /// single cast bridges the two (e.g. `ptr`↔`float`) it yields a typed
    /// `undef` rather than emitting an ill-typed instruction.
    /// Build a `Func$ { code, target }` value-struct in a fresh alloca (two
    /// stores + a load) and return the loaded struct. Emitted at the producer
    /// site, in the current block, so the alloca/stores/load dominate the use
    /// (no cross-merge production, §5.6). `target` is `null` for a non-capturing
    /// lambda / static method-ref thunk, the env for a capturing closure.
    fn build_func_value(&mut self, code: Value, target: Value) -> Value {
        let fid = self.structs.func_struct;
        let slot = self.fb.alloca(IrType::Struct(fid));
        let code_addr = self.fb.field_addr(slot.clone(), fid, 0);
        self.fb.store(code_addr, code);
        let target_addr = self.fb.field_addr(slot.clone(), fid, 1);
        self.fb.store(target_addr, target);
        self.fb.load(slot, IrType::Struct(fid))
    }

    /// Extract the `code` field (`Ptr`) of a `$Func` value-struct `v`. Spills the
    /// aggregate to a fresh alloca and reads field 0 — used by `f == null`, which
    /// is defined as `f.code == null` (§5.4).
    fn func_code_field(&mut self, v: Value) -> Value {
        let fid = self.structs.func_struct;
        let slot = self.fb.alloca(IrType::Struct(fid));
        self.fb.store(slot.clone(), v);
        let code_addr = self.fb.field_addr(slot, fid, 0);
        self.fb.load(code_addr, IrType::Ptr)
    }

    fn coerce(&mut self, v: Value, from: IrType, to: IrType) -> Value {
        if from == to {
            return v;
        }
        // N13: into a `Nullable<T>`: `null` is the empty value, a `U?` is
        // converted member by member, anything else is wrapped as present.
        if let Some(inner) = nullable_inner(self.structs, to) {
            if matches!(v, Value::Const(Const::Null)) {
                return zero_of(to);
            }
            let (has, val) = if let Some(fi) = nullable_inner(self.structs, from) {
                let (h, x) = self.nullable_parts(v, from);
                (h, self.coerce(x, fi, inner))
            } else {
                (Value::bool(true), self.coerce(v, from, inner))
            };
            return self.nullable_make(to, val, has);
        }
        // N13: out of a `Nullable<T>` (a cast `(int)n`): its value.
        if let Some(inner) = nullable_inner(self.structs, from) {
            let (_, val) = self.nullable_parts(v, from);
            return self.coerce(val, inner, to);
        }
        // N11: a primitive-backed struct (`struct X : int32`) converts to and
        // from numbers through its `$value`.
        if let IrType::Struct(id) = to
            && let Some(&p) = self.structs.prim_backed.get(&id)
            && (from.is_int() || from.is_float())
        {
            let pv = self.coerce(v, from, p);
            let slot = self.fb.alloca(to);
            self.fb.store(slot.clone(), zero_of(to));
            let fa = self.fb.field_addr(slot.clone(), id, 0);
            self.fb.store(fa, pv);
            return self.fb.load(slot, to);
        }
        // (`this` inside its own methods is a pointer to the struct.)
        if let IrType::Ref(id) = from
            && let Some(&p) = self.structs.prim_backed.get(&id)
            && (to.is_int() || to.is_float())
        {
            let fa = self.fb.field_addr(v, id, 0);
            let pv = self.fb.load(fa, p);
            return self.coerce(pv, p, to);
        }
        if let IrType::Struct(id) = from
            && let Some(&p) = self.structs.prim_backed.get(&id)
            && (to.is_int() || to.is_float())
        {
            let slot = self.fb.alloca(from);
            self.fb.store(slot.clone(), v);
            let fa = self.fb.field_addr(slot, id, 0);
            let pv = self.fb.load(fa, p);
            return self.coerce(pv, p, to);
        }
        // To bool is a truthiness test, not a bit-level cast.
        if to == IrType::Bool {
            return self.coerce_bool(v, from);
        }
        // Target-typed literal: a C-string (`char8*`/`Ptr`, e.g. a string
        // literal) used where `String` is expected → construct a `String` from
        // it. So `String s = "hi"` and passing a literal to a `String` param /
        // returning one all wrap automatically.
        if from == IrType::Ptr
            && let IrType::Ref(rid) = to
            && self.structs.by_name.get("String") == Some(&rid)
        {
            return self.construct_string(v);
        }
        // FV-T3 (§5.4): a bare code `Ptr` (a non-capturing lambda address or a
        // static method-ref `$mref$` thunk) crossing into a `Func$`-typed slot /
        // param / return auto-wraps to `Func${code = v, target = null}`. A
        // `Const::Null` flows through the same arm (its IR type is `Ptr`) to
        // `Func${null, null}`, giving `function R(P) f = null;` a defined value.
        // There is deliberately NO `Func$ → Ptr` path (it would drop `target`).
        if from == IrType::Ptr && to == IrType::Struct(self.structs.func_struct) {
            return self.build_func_value(v, Value::Const(Const::Null));
        }
        // RF-T4: a `Ref(id)` (pointer to a struct body) assigned into a by-value
        // `Struct(id)` slot loads the aggregate by value (a copy). This is how
        // `Type d = typeof(Dog);` works — `typeof` yields a `Ref(Type)` (pointer
        // to the per-type `%struct.Type` constant) and a `Type` LOCAL is a
        // by-value `Struct(Type)`. The copy is the metatype value; direct
        // `typeof(T).GetName()` (no local) keeps the `Ref` and never hits this.
        if let (IrType::Ref(rid), IrType::Struct(sid)) = (from, to)
            && rid == sid
        {
            return self.fb.load(v, to);
        }
        match (from, to) {
            // Same-width integers share one LLVM type (signedness isn't in the
            // type), so no cast is needed.
            (a, b) if a.is_int() && b.is_int() && a.bit_width() == b.bit_width() => v,
            (a, b) if a.is_int() && b.is_int() => {
                let kind = if b.bit_width() > a.bit_width() {
                    if a.is_signed() {
                        CastKind::SExt
                    } else {
                        CastKind::ZExt
                    }
                } else {
                    CastKind::Trunc
                };
                self.fb.cast(kind, v, to)
            }
            (a, b) if a.is_int() && b.is_float() => {
                let kind = if a.is_signed() {
                    CastKind::SiToFp
                } else {
                    CastKind::UiToFp
                };
                self.fb.cast(kind, v, to)
            }
            (a, b) if a.is_float() && b.is_int() => {
                let kind = if b.is_signed() {
                    CastKind::FpToSi
                } else {
                    CastKind::FpToUi
                };
                self.fb.cast(kind, v, to)
            }
            (a, b) if a.is_float() && b.is_float() => {
                let kind = if b.bit_width() > a.bit_width() {
                    CastKind::FpExt
                } else {
                    CastKind::FpTrunc
                };
                self.fb.cast(kind, v, to)
            }
            // Pointer-like (`Ptr`/`Ref`) ↔ pointer-like: same LLVM `ptr`, so a
            // plain reinterpret (no cast instruction needed).
            (a, b) if a.is_pointer() && b.is_pointer() => v,
            (a, b) if a.is_pointer() && b.is_int() => self.fb.cast(CastKind::PtrToInt, v, to),
            (a, b) if a.is_int() && b.is_pointer() => self.fb.cast(CastKind::IntToPtr, v, to),
            // N10: a user conversion operator (`static implicit operator T(F)`
            // on either side). Otherwise no cast bridges the gap: the undef
            // keeps the IR well-typed and the undef lint reports its line.
            _ => match self.try_conversion_operator(v, from, to) {
                Some(r) => r,
                None => undef(to),
            },
        }
    }

    /// N10: call a conversion operator `operator To(From)` declared on `to`'s
    /// or `from`'s type. Exact parameter match first, then one the value
    /// converts to by a numeric or pointer cast.
    fn try_conversion_operator(&mut self, v: Value, from: IrType, to: IrType) -> Option<Value> {
        let owners: Vec<StructId> = [to, from]
            .iter()
            .filter_map(|t| match t {
                IrType::Struct(id) | IrType::Ref(id) => Some(*id),
                _ => None,
            })
            .collect();
        let mut exact = None;
        let mut loose = None;
        for id in owners {
            for (key, sigs) in &self.structs.methods[id.0 as usize] {
                let k: String = key.split_whitespace().collect();
                let Some(rest) = k.strip_prefix("operator") else { continue };
                if !rest.starts_with(|c: char| c.is_alphabetic() || c == '_') {
                    continue;
                }
                for sig in sigs {
                    if sig.is_instance || sig.params.len() != 1 || sig.ret != to {
                        continue;
                    }
                    let p = sig.params[0];
                    if p == from {
                        exact.get_or_insert_with(|| sig.clone());
                    } else if (p.is_int() || p.is_float() || p.is_pointer())
                        && (from.is_int() || from.is_float() || from.is_pointer())
                    {
                        loose.get_or_insert_with(|| sig.clone());
                    }
                }
            }
        }
        let sig = exact.or(loose)?;
        let a = self.coerce(v, from, sig.params[0]);
        Some(self.fb.call(sig.full_name.clone(), vec![a], sig.ret))
    }
}

fn with_float(is_float: bool, int_op: IrBin, float_op: IrBin) -> IrBin {
    if is_float { float_op } else { int_op }
}

/// Float bit width, or 0 for non-floats (helper for [`common_type`]).
fn float_bits(t: IrType) -> u16 {
    if t.is_float() { t.bit_width() } else { 0 }
}

/// The common type two operands are promoted to for a binary op. Mirrors a
/// C-like promotion: any float wins; otherwise the wider integer (signed if
/// either is). Pointers have no LLVM arithmetic/compare ops, so a pointer
/// operand drops into the integer domain (address arithmetic).
fn common_type(a: IrType, b: IrType) -> IrType {
    let t = match (a, b) {
        _ if a == b => a,
        (x, y) if x.is_float() || y.is_float() => IrType::Float {
            bits: float_bits(x).max(float_bits(y)).max(32),
        },
        (x, y) if x.is_int() && y.is_int() => {
            let bits = x.bit_width().max(y.bit_width()).max(1);
            if bits <= 1 {
                IrType::Bool
            } else {
                IrType::Int {
                    bits,
                    signed: x.is_signed() || y.is_signed(),
                }
            }
        }
        // ptr/int mix, ptr/float, void, … → integer domain.
        _ => IrType::I64,
    };
    if t == IrType::Ptr { IrType::I64 } else { t }
}

fn cmp_pred(op: AstBin, ty: IrType) -> CmpPred {
    let f = ty.is_float();
    let s = ty.is_signed();
    match op {
        AstBin::Eq => {
            if f {
                CmpPred::FOeq
            } else {
                CmpPred::Eq
            }
        }
        AstBin::Ne => {
            if f {
                CmpPred::FOne
            } else {
                CmpPred::Ne
            }
        }
        AstBin::Lt => float_signed(f, s, CmpPred::FOlt, CmpPred::Slt, CmpPred::Ult),
        AstBin::Le => float_signed(f, s, CmpPred::FOle, CmpPred::Sle, CmpPred::Ule),
        AstBin::Gt => float_signed(f, s, CmpPred::FOgt, CmpPred::Sgt, CmpPred::Ugt),
        AstBin::Ge => float_signed(f, s, CmpPred::FOge, CmpPred::Sge, CmpPred::Uge),
        _ => CmpPred::Eq,
    }
}

fn float_signed(f: bool, s: bool, fp: CmpPred, signed: CmpPred, unsigned: CmpPred) -> CmpPred {
    if f {
        fp
    } else if s {
        signed
    } else {
        unsigned
    }
}

/// The arithmetic op behind a compound assignment (`+=` → `Add`); `None` for
/// plain `=` and not-yet-lowered forms (`??=`).
fn compound_op(op: AssignOp) -> Option<AstBin> {
    Some(match op {
        AssignOp::Assign => return None,
        AssignOp::Add => AstBin::Add,
        AssignOp::Sub => AstBin::Sub,
        AssignOp::Mul => AstBin::Mul,
        AssignOp::Div => AstBin::Div,
        AssignOp::Mod => AstBin::Mod,
        AssignOp::And => AstBin::BitAnd,
        AssignOp::Or => AstBin::BitOr,
        AssignOp::Xor => AstBin::BitXor,
        AssignOp::Shl => AstBin::Shl,
        AssignOp::Shr => AstBin::Shr,
        AssignOp::NullCoalesce => return None,
    })
}

/// Whether evaluating `e` twice is safe (no side effects / no allocation): a bare
/// identifier, `this`, or a member/index/paren chain over such. Used to decide
/// whether a `?.M()` can re-evaluate its receiver in the non-null branch.
fn is_idempotent(e: &Expr) -> bool {
    match e {
        Expr::Ident(_) | Expr::This(_) => true,
        Expr::Paren { inner, .. } => is_idempotent(inner),
        Expr::Member { base, .. } => is_idempotent(base),
        Expr::Index { base, args, .. } => is_idempotent(base) && args.iter().all(is_idempotent),
        _ => false,
    }
}

fn zero_of(ty: IrType) -> Value {
    match ty {
        IrType::Float { .. } => Value::float(0.0, ty),
        IrType::Bool => Value::bool(false),
        IrType::Ptr => Value::Const(Const::Null),
        IrType::Void => Value::Const(Const::Undef(ty)),
        IrType::Int { .. } => Value::int(0, ty),
        // A reference's zero is the null pointer.
        IrType::Ref(_) => Value::Const(Const::Null),
        // N10: an aggregate's zero is `zeroinitializer`, never `undef`.
        IrType::Struct(_) => Value::Const(Const::Zero(ty)),
    }
}

fn undef(ty: IrType) -> Value {
    Value::Const(Const::Undef(ty))
}

/// Decode a char-literal token (`'A'`, `'\n'`, `'\''`, …) to its code value.
/// Common C escapes; otherwise the first character's scalar value.
fn decode_char_literal(raw: &str) -> i128 {
    let body = raw.strip_prefix('\'').unwrap_or(raw);
    let body = body.strip_suffix('\'').unwrap_or(body);
    let mut chars = body.chars();
    match chars.next() {
        Some('\\') => match chars.next() {
            Some('n') => 10,
            Some('t') => 9,
            Some('r') => 13,
            Some('0') => 0,
            Some('\\') => 92,
            Some('\'') => 39,
            Some('"') => 34,
            Some(c) => c as i128,
            None => 0,
        },
        Some(c) => c as i128,
        None => 0,
    }
}

/// Decode a string-literal token (surrounding quotes + escapes) into its
/// runtime bytes. Handles plain `"..."` with the common C escapes; the `@`
/// (verbatim) / `$` (interpolated) prefixes are stripped best-effort —
/// interpolation itself isn't lowered yet, so `$"…"` keeps its literal text.
fn decode_string_literal(raw: &str) -> String {
    let verbatim = raw.starts_with('@') || raw.starts_with("$@") || raw.starts_with("@$");
    let body = raw.trim_start_matches(['@', '$']);
    let body = body.strip_prefix('"').unwrap_or(body);
    let body = body.strip_suffix('"').unwrap_or(body);
    if verbatim {
        return body.replace("\"\"", "\"");
    }
    let mut out = String::with_capacity(body.len());
    let mut chars = body.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('0') => out.push('\0'),
            Some('\\') => out.push('\\'),
            Some('"') => out.push('"'),
            Some('\'') => out.push('\''),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

/// Map an AST type to its concrete IR type. Reference/unknown types collapse
/// to an opaque pointer (correct for classes; a kernel approximation for
/// value structs/tuples until the layout sprint).
/// The class name a `new`/`scope` operand constructs: `C`, `C(args)`, and
/// `C<T>(args)` all name `C`.
/// For a `new Name<Args>(…)` operand, the generic name and its type arguments
/// (digging through the wrapping `Call`/`Paren`). `None` for a non-generic
/// `new`. Lets `lower_new` resolve the monomorphized class.
fn generic_new_parts<'a>(e: &'a Expr, src: &'a str) -> Option<(&'a str, &'a [AstType])> {
    match e {
        Expr::Paren { inner, .. } => generic_new_parts(inner, src),
        Expr::Call { callee, .. } => generic_new_parts(callee, src),
        Expr::Generic { base, args, .. } => match &**base {
            Expr::Ident(s) => Some((s.text(src), args.as_slice())),
            _ => None,
        },
        _ => None,
    }
}

/// N11: `.(args)` or `.() { … }` — a `new`/`scope` operand whose class comes
/// from the target type.
fn is_dot_new_operand(e: &Expr, src: &str) -> bool {
    match e {
        Expr::Call { callee, .. } => {
            matches!(&**callee, Expr::DotIdent { name, .. } if name.text(src) == ".")
        }
        Expr::Initializer { base, .. } => is_dot_new_operand(base, src),
        _ => false,
    }
}

fn ctor_class_name<'s>(e: &Expr, src: &'s str) -> Option<&'s str> {
    match e {
        Expr::Ident(s) => Some(s.text(src)),
        Expr::Paren { inner, .. } => ctor_class_name(inner, src),
        Expr::Call { callee, .. } => ctor_class_name(callee, src),
        Expr::Generic { base, .. } => ctor_class_name(base, src),
        _ => None,
    }
}

/// The external symbol a body-less `[Intrinsic("sym")]` / `[LinkName("sym")]`
/// method binds to (so `Internal.MemCpy` calls `memcpy`). `None` if the method
/// has no such attribute.
/// Whether a member carries the `[Comptime]` attribute — marking it as
/// compile-time-only code that the comptime evaluator JIT-runs and folds into
/// literals at its call sites (rather than emitting into the final program).
fn has_comptime_attr(attrs: &[Attribute], src: &str) -> bool {
    attrs.iter().any(|a| {
        matches!(&a.name,
            AstType::Path { segments, .. }
                if segments.last().map(|s| s.name.text(src)) == Some("Comptime"))
    })
}

/// Whether a member carries the bare `[EmitGenerator]` marker attribute. Read
/// only together with `[Comptime]` (see [`comptime_emitter_of`]); a method with
/// `[EmitGenerator]` alone is not an emission generator.
fn has_emit_generator_attr(attrs: &[Attribute], src: &str) -> bool {
    attrs.iter().any(|a| {
        matches!(&a.name,
            AstType::Path { segments, .. }
                if segments.last().map(|s| s.name.text(src)) == Some("EmitGenerator"))
    })
}

/// Whether a method is a **comptime emission generator** (comptime-breadth §3.3,
/// CB-T3): it must carry **both** `[Comptime]` and `[EmitGenerator]`. The bare
/// `[EmitGenerator]` marker parses with the existing attribute grammar (CB-T2);
/// requiring both means an ordinary `[Comptime]` fold function (which the corpus
/// uses heavily) is never misclassified — so `emit_jobs` stays empty for every
/// current corpus program and emission is a no-op there. When this is true, sema
/// records an [`EmitJob`] and rewrites the generator body's
/// `Compiler.EmitTypeBody(text)` calls into the `__newbf_ct_emit` host shim.
fn comptime_emitter_of(attrs: &[Attribute], src: &str) -> bool {
    has_comptime_attr(attrs, src) && has_emit_generator_attr(attrs, src)
}

/// RF-T3: the module-wide default reflection policy for a type with **no**
/// `[Reflect]` / `[AlwaysInclude]` attribute (reflection.md §5.2). v1 default is
/// `TYPE` — name + id + size are always available, but field/method tables are
/// **stripped** unless the type opts in. (This is the differential the strip
/// tests pin: a `[Reflect(.Fields)]` class emits its field table, an unmarked
/// class does not.)
fn reflect_default() -> ReflectPolicy {
    ReflectPolicy::TYPE
}

/// RF-T3: the simple (last-segment) name of an attribute, e.g. `Reflect`,
/// `AlwaysInclude`, `Comptime`. `None` for a non-path attribute name.
fn attr_simple_name<'a>(a: &Attribute, src: &'a str) -> Option<&'a str> {
    match &a.name {
        AstType::Path { segments, .. } => segments.last().map(|s| s.name.text(src)),
        _ => None,
    }
}

/// RF-T3: map a single `[Reflect(...)]` enum-flag argument's identifier text to
/// the policy bit(s) it sets (reflection.md §5.2). RF-T0 captured `.Fields` as an
/// `Expr::DotIdent { name }`; a bare flag identifier (`Fields`) arrives as an
/// `Expr::Ident`. Unknown flags contribute nothing (forward-compatible).
fn reflect_flag_bits(arg: &Expr, src: &str) -> ReflectPolicy {
    let ident = match arg {
        Expr::DotIdent { name, .. } => Some(name.text(src)),
        Expr::Ident(s) => Some(s.text(src)),
        _ => None,
    };
    match ident {
        Some("Fields") => ReflectPolicy::FIELDS,
        Some("Methods") => ReflectPolicy::METHODS,
        // `.All` ⇒ everything (fields + methods + type minimum).
        Some("All") => ReflectPolicy::ALL,
        _ => ReflectPolicy(0),
    }
}

/// RF-T3: compute a type's reflection **strip policy** from its attributes
/// (reflection.md §5.2). Pure string/enum matching — no comptime, no LLVM:
///   * `[AlwaysInclude]` ⇒ `ALL` (every table emitted).
///   * `[Reflect]` (no args) ⇒ `TYPE | FIELDS | METHODS` (the full default opt-in).
///   * `[Reflect(.Fields)]` / `[Reflect(.Methods)]` / `[Reflect(.All)]` ⇒ the
///     `TYPE` minimum OR'd with the named flag bit(s) (multiple args OR together,
///     e.g. `[Reflect(.Fields, .Methods)]`).
///   * none of the above ⇒ the module `default`.
/// `[Reflect]` and `[AlwaysInclude]` are additive: the strongest wins (their bits
/// are OR'd), so an explicit flag never *demotes* below the `default`.
fn reflect_policy(attrs: &[Attribute], src: &str, default: ReflectPolicy) -> ReflectPolicy {
    let mut policy = ReflectPolicy::NONE;
    let mut saw_reflect_attr = false;
    for a in attrs {
        match attr_simple_name(a, src) {
            Some("AlwaysInclude") => {
                saw_reflect_attr = true;
                policy = ReflectPolicy(policy.0 | ReflectPolicy::ALL.0);
            }
            Some("Reflect") => {
                saw_reflect_attr = true;
                if a.args.is_empty() {
                    // Bare `[Reflect]` ⇒ the full opt-in (type + fields + methods).
                    policy = ReflectPolicy(
                        policy.0
                            | ReflectPolicy::TYPE.0
                            | ReflectPolicy::FIELDS.0
                            | ReflectPolicy::METHODS.0,
                    );
                } else {
                    // `[Reflect(.Fields | .Methods | .All)]` ⇒ the TYPE minimum
                    // OR'd with each named flag.
                    policy = ReflectPolicy(policy.0 | ReflectPolicy::TYPE.0);
                    for arg in &a.args {
                        policy = ReflectPolicy(policy.0 | reflect_flag_bits(arg, src).0);
                    }
                }
            }
            _ => {}
        }
    }
    if saw_reflect_attr {
        policy
    } else {
        default
    }
}

fn extern_symbol(attrs: &[Attribute], src: &str) -> Option<String> {
    for a in attrs {
        let aname = match &a.name {
            AstType::Path { segments, .. } => segments.last().map(|s| s.name.text(src)),
            _ => None,
        };
        if matches!(aname, Some("Intrinsic" | "LinkName"))
            && let Some(Expr::Str(s)) = a.args.first()
        {
            return Some(decode_string_literal(s.text(src)));
        }
    }
    None
}

/// The constructor argument expressions in a `new` operand: `new C(a, b)` →
/// `[a, b]`; empty for `new C` / `new C()`.
fn ctor_args(e: &Expr) -> &[Expr] {
    match e {
        Expr::Call { args, .. } => args,
        Expr::Paren { inner, .. } => ctor_args(inner),
        _ => &[],
    }
}

/// The element type of an AST pointer type (`T*` → `T`) for typed indexing,
/// resolving generic type-parameters through `env` so a `T*` field/local in a
/// monomorph strides by `T`'s concrete size (`List<int32>`'s buffer steps by 4,
/// not 8). `None` for non-pointer types.
fn pointer_elem_env(ty: &AstType, src: &str, structs: &StructTable, env: TyEnv) -> Option<IrType> {
    match ty {
        AstType::Pointer { inner, .. } => Some(lower_ty_env(inner, src, structs, env)),
        // A heap array `T[]` records its element type so `a[i]` indexes through
        // the same typed-pointer path (the value is a pointer to the elements).
        AstType::Array { inner, .. } => Some(lower_ty_env(inner, src, structs, env)),
        AstType::Nullable { inner, .. } => pointer_elem_env(inner, src, structs, env),
        _ => None,
    }
}

/// A generic type-parameter environment: param name → the concrete IR type it
/// was monomorphized to. Empty for ordinary (non-generic) lowering.
type TyEnv<'a> = &'a [(String, IrType)];

/// Whether a parameter is passed by reference (`ref`/`out`): the caller passes
/// the address of an lvalue and the callee reads/writes through it. `ref` and
/// `out` are identical at the IR level — both a pointer to the caller's
/// storage; `out`'s definite-assignment requirement isn't enforced yet.
fn is_by_ref(p: &AstParam) -> bool {
    matches!(
        p.modifier,
        Some((ParamModifier::Ref | ParamModifier::Out | ParamModifier::ThisRef, _))
    )
}

/// A parameter's IR type in ABI order: a by-ref (`ref`/`out`) parameter is a
/// raw pointer to the caller's storage; any other is its value type. Used at
/// every signature-building site so the mangled symbol and the call's coercions
/// agree on the pointer shape.
fn param_ir_ty(p: &AstParam, src: &str, structs: &StructTable, env: TyEnv) -> IrType {
    if is_by_ref(p) {
        // A `ref`/`out` param is always a pointer to caller storage — even a
        // `ref function R(P)` stays a bare `Ptr`, never a `Func$`.
        IrType::Ptr
    } else {
        // FV-T3: a by-value `function R(P)` *parameter* is a closure-carrying
        // position, so it lowers to the `$Func` value-struct (delegate-gated in
        // `lower_value_ty`). This makes both the emitted callee param and the
        // recorded `MethodSig.params` (the call-site coercion target) `Func$`.
        lower_value_ty(&p.ty, src, structs, env)
    }
}

/// FV-T6b: the *inner* Beef function signature `(ret, ptys)` of a by-value
/// `function R(P)` parameter, lowered to IR types under `env` — `None` for any
/// other parameter (including a `ref`/`out` function pointer, a `delegate`, or a
/// non-function param). This is the per-param companion to [`param_ir_ty`]: where
/// `param_ir_ty` erases the signature down to a uniform `$Func` value-struct,
/// this preserves the `(ret, ptys)` so the call site can target-type an INLINE
/// lambda argument's params (`xs.Map<int32>(x => x*10)`) — the lambda's `x`
/// binds at `ptys[0]` even though no declared `function`-typed local supplied it.
/// Recorded parallel to `MethodSig.params` and read in `lower_program`'s emit
/// pass. Nested function types inside `P`/`R` lower to `$Func` (one layer).
fn param_fn_sig(
    p: &AstParam,
    src: &str,
    structs: &StructTable,
    env: TyEnv,
) -> Option<(IrType, Vec<IrType>)> {
    if is_by_ref(p) {
        return None;
    }
    match &p.ty {
        AstType::Function {
            return_ty,
            params: fps,
            is_delegate: _,
            ..
        } => {
            let ret = lower_value_ty(return_ty, src, structs, env);
            let ptys: Vec<IrType> = fps
                .iter()
                .map(|t| fn_param_ty(t, src, structs, env))
                .collect();
            Some((ret, ptys))
        }
        // N4/DE-T1: a named concrete delegate param target-types a lambda arg.
        _ => delegate_sig_of(&p.ty, src, structs, env),
    }
}

/// FV-T7: the *inner* Beef function signature `(ret, ptys)` of a `function R(P)`
/// **return type**, lowered under `env` — `None` for any non-function (or
/// `delegate`) return type. The return-type companion to [`param_fn_sig`]: where
/// the method's `ret` IR type erases a `function R(P)` return to the uniform
/// `$Func` value-struct, this preserves `(ret, ptys)` so a lambda written
/// directly in a `return` position (`return x => x + n;`) can target-type its
/// untyped params from the declared return signature — exactly as a call-arg
/// inline lambda is target-typed from the resolved callee param sig (T6b). Used
/// to seed `Lowerer.ret_fn_sig`.
fn ret_fn_sig_of_ty(ty: &AstType, src: &str, structs: &StructTable, env: TyEnv) -> Option<(IrType, Vec<IrType>)> {
    match ty {
        AstType::Function {
            return_ty,
            params: fps,
            is_delegate: _,
            ..
        } => {
            let ret = lower_value_ty(return_ty, src, structs, env);
            let ptys: Vec<IrType> = fps
                .iter()
                .map(|t| fn_param_ty(t, src, structs, env))
                .collect();
            Some((ret, ptys))
        }
        // N4/DE-T1: a named concrete delegate return type.
        _ => delegate_sig_of(ty, src, structs, env),
    }
}

/// The monomorphized symbol name of a generic instantiation: `Box<int>` →
/// `Box$i64`, `Pair<int32>` → `Pair$i32` (reusing the overload type codes).
fn mangle_generic(name: &str, args: &[IrType]) -> String {
    format!("{name}${}", type_codes(args))
}

/// The owner-qualified symbol of a generic-*method* monomorph.
/// `Some(id)` → `"{prefixes[id]}{name}${codes}"` (e.g. `"Box.Get$i32"`),
/// `None`    → `"{name}${codes}"` (free / bare-cross-class static — identical to
/// the old name-only `mangle_generic` output). `prefixes[id]` already encodes
/// the owner's full path *and* its monomorph args (`"List$i64."`), and
/// `type_codes` never emits `.`, so the dot is a safe owner separator.
///
/// GM-A1 always passes `None`, so the produced symbol is byte-identical to
/// today's; later tasks pass `Some(owner)` to disambiguate same-named methods
/// in different types.
fn mangle_generic_method(
    owner: Option<StructId>,
    name: &str,
    args: &[IrType],
    t: &StructTable,
) -> String {
    let codes = type_codes(args);
    match owner {
        Some(id) => format!("{}{name}${codes}", t.prefixes[id.0 as usize]),
        None => format!("{name}${codes}"),
    }
}

/// The method name of a generic-call callee base — `Name` for a bare
/// `Name<Args>(…)` and `Type.Name` qualified call alike. Generic methods use
/// global-name mangling (no owner), so both resolve to the same monomorph.
fn generic_callee_name<'b>(base: &'b Expr, src: &'b str) -> Option<&'b str> {
    match base {
        Expr::Ident(s) => Some(s.text(src)),
        Expr::Member { name, .. } => Some(name.text(src)),
        _ => None,
    }
}

/// Like [`lower_ty_env`], but a `function R(P)` in a *closure-carrying* position
/// (a param, a local, or a return type) lowers to the two-word `$Func`
/// value-struct (`Struct(func_struct)`) rather than a bare code pointer, so the
/// function value's representation (`code` + `target`) travels with it under one
/// uniform calling convention. Fields, casts, and extern callback tables
/// (C-ABI function-pointer positions, e.g. `BfRtCallbacks`) must NOT use this —
/// they keep calling `lower_ty_env`, which lowers `AstType::Function` to bare
/// `Ptr`, preserving their layout.
///
/// **Delegate gating (doc §6):** only a `function R(P)` type is swept into
/// `Func$`. A `delegate R(P)` (parsed as the same `AstType::Function` node but
/// with `is_delegate == true`) is Beef's heap GC object and is **not** widened in
/// this slice — it stays a bare `Ptr` (T8 groundwork). Several corlib-slice files
/// (`Array.bf`, `Lazy.bf`, `Platform.bf`, …) have `delegate`-typed params/locals;
/// widening them would change layout and break the verify corpus.
fn lower_value_ty(ty: &AstType, src: &str, structs: &StructTable, env: TyEnv) -> IrType {
    if let AstType::Function {
        is_delegate: _, ..
    } = ty
    {
        return IrType::Struct(structs.func_struct);
    }
    // N4/DE-T1: a named concrete delegate aliases the same `$Func`.
    if delegate_sig_of(ty, src, structs, env).is_some() {
        return IrType::Struct(structs.func_struct);
    }
    lower_ty_env(ty, src, structs, env)
}

/// Lower a type, resolving generic type-parameters through `env` (so a `T`
/// field of a monomorphized `Box<int>` becomes `i64`) and generic
/// instantiations through the monomorphized symbol table (`Box<int>` → the
/// registered `Box$i64`). An `AstType::Function` (both `function` and
/// `delegate`) lowers to bare `Ptr` here; the closure-carrying `Func$` widening
/// lives only in [`lower_value_ty`].
fn lower_ty_env(ty: &AstType, src: &str, structs: &StructTable, env: TyEnv) -> IrType {
    match ty {
        AstType::Path { segments, .. } if segments.len() == 1 && segments[0].args.is_empty() => {
            let name = segments[0].name.text(src);
            // A bare type-parameter resolves through the monomorphization env.
            if let Some((_, t)) = env.iter().find(|(n, _)| n.as_str() == name) {
                return *t;
            }
            // An int-backed enum type is just `int32`.
            // A payload-bearing enum lowers to its tagged-union struct; a plain
            // int-backed enum is `int32`.
            if let Some(&id) = structs.payload_enums.get(name) {
                return IrType::Struct(id);
            }
            if structs.enums.contains_key(name) {
                return IrType::Int {
                    bits: 32,
                    signed: true,
                };
            }
            structs.ty_of(name).unwrap_or_else(|| primitive(name))
        }
        // A generic instantiation `Name<Args>` → its monomorphized type.
        AstType::Path { segments, .. } if segments.len() == 1 && !segments[0].args.is_empty() => {
            let name = segments[0].name.text(src);
            let args: Vec<IrType> = segments[0]
                .args
                .iter()
                .map(|a| lower_ty_env(a, src, structs, env))
                .collect();
            let mangled = mangle_generic(name, &args);
            if let Some(t) = structs.ty_of(&mangled) {
                return t;
            }
            if event_inner_ty(ty, src).is_some()
                && let Some(&mid) = structs.by_name.raw("Multicast")
            {
                return IrType::Struct(mid);
            }
            IrType::Ptr
        }
        AstType::Pointer { .. } => IrType::Ptr,
        // N11: a fixed-size array `T[N]` is its synthesized value struct.
        AstType::Sized { .. } => {
            let Some((base, dims)) = sized_shape(ty, src) else { return IrType::Ptr };
            let mut ety = lower_ty_env(base, src, structs, env);
            for &n in dims.iter().rev() {
                match structs.sized.get(&(type_codes(&[ety]), n)) {
                    Some(&id) => ety = IrType::Struct(id),
                    None => return IrType::Ptr,
                }
            }
            ety
        }
        // A heap array `T[]` is a pointer to its elements (length-prefixed block).
        AstType::Array { .. } => IrType::Ptr,
        // N13: `T?` of a value type is `Nullable<T>` (value + has-value flag)
        // when that monomorph was collected; a class `T?` is just `T`.
        AstType::Nullable { inner, .. } => {
            let it = lower_ty_env(inner, src, structs, env);
            nullable_struct(structs, it).map_or(it, IrType::Struct)
        }
        // A tuple resolves to its synthetic value struct (registered by the
        // pre-pass under the element `type_codes`). Unregistered ⇒ a pointer-
        // sized fallback (only reached for tuples in positions the pass skips).
        AstType::Tuple { elems, .. } => {
            let etys: Vec<IrType> = elems
                .iter()
                .map(|e| lower_ty_env(e, src, structs, env))
                .collect();
            structs
                .tuples
                .get(&type_codes(&etys))
                .map(|&id| IrType::Struct(id))
                .unwrap_or(IrType::Ptr)
        }
        _ => IrType::Ptr,
    }
}

fn primitive(name: &str) -> IrType {
    match name {
        "void" => IrType::Void,
        "bool" => IrType::Bool,
        "int" | "int64" | "intptr" => IrType::I64,
        "int8" => IrType::I8,
        "int16" => IrType::I16,
        "int32" => IrType::I32,
        "uint" | "uint64" | "uintptr" => IrType::U64,
        "uint8" | "char8" => IrType::U8,
        "uint16" | "char16" => IrType::Int {
            bits: 16,
            signed: false,
        },
        "uint32" | "char32" => IrType::U32,
        "float" => IrType::F32,
        "double" => IrType::F64,
        // A named non-primitive type is a reference (class) — a pointer.
        _ => IrType::Ptr,
    }
}

/// N9: the symbol suffix of an extension's field-initializer method, unique per
/// extension declaration (its name's file and offset).
fn ext_finit_suffix(td: &TypeDecl) -> String {
    let _sg = crate::scope::enter_decl(td);
    format!("$finit$x{}_{}", td.name.file.0, td.name.lo)
}

/// Evaluate a *constant* field default initializer (`int32 v = 9;`) to an IR
/// constant typed for the field `fty`. Handles the common literal forms (incl. a
/// negated numeric literal and parentheses); returns `None` for anything that
/// isn't a compile-time literal (a call / `new` / enum-const default — applied
/// at construction later, a follow-on).
fn const_field_init(init: &Expr, fty: IrType, src: &str) -> Option<Const> {
    match init {
        Expr::Int(s) => Some(Const::Int(parse_int(s.text(src)), fty)),
        Expr::Float(s) => Some(Const::Float(parse_float(s.text(src)), fty)),
        Expr::Bool(s) => Some(Const::Bool(s.text(src) == "true")),
        Expr::Char(s) => Some(Const::Int(decode_char_literal(s.text(src)), fty)),
        Expr::Null(_) => Some(Const::Null),
        Expr::Paren { inner, .. } => const_field_init(inner, fty, src),
        Expr::Unary {
            op: UnOp::Neg,
            operand,
            ..
        } => match &**operand {
            Expr::Int(s) => Some(Const::Int(-parse_int(s.text(src)), fty)),
            Expr::Float(s) => Some(Const::Float(-parse_float(s.text(src)), fty)),
            _ => None,
        },
        _ => None,
    }
}

/// CA-T1: const-fold a single custom-attribute constructor argument expression
/// to a [`Const`] (custom-attributes.md §3.2). Modelled on [`const_field_init`]
/// but with no target field type (so int/char literals fold to the i64-slot
/// encoding, §2.4) and an added string-literal arm:
///   * `Int`/`Char` → `Const::Int(_, IrType::I64)` (the uniform i64 slot);
///   * `Bool` → `Const::Bool`;
///   * `Str` → `Const::Str(decode_string_literal(...))`;
///   * a nested `Unary { op: Neg, operand: Int }` → the negated int (negative
///     literals arrive as this shape, NOT a flat `Expr::Neg` — `:12826`);
///   * `Paren` → fold the inner expr.
/// Everything else (`Float`, `Null`, `typeof(X)`, non-literal exprs) returns
/// `None` and is DROPPED (v1 stores only Int/Bool/Str; float/non-scalar args are
/// deferred, §5). **Footgun:** a dropped arg shrinks `argCount` and shifts every
/// later `GetIntArg(i)` / `GetStrArg(i)` index — v1 demos use only directly
/// foldable int/bool/string literals so no drop occurs (documented for CA-T5).
fn attr_arg_const(arg: &Expr, src: &str) -> Option<Const> {
    match arg {
        // No target field type: int/char args fold to the uniform i64 slot.
        Expr::Int(s) => Some(Const::Int(parse_int(s.text(src)), IrType::I64)),
        Expr::Char(s) => Some(Const::Int(decode_char_literal(s.text(src)), IrType::I64)),
        Expr::Bool(s) => Some(Const::Bool(s.text(src) == "true")),
        Expr::Str(s) => Some(Const::Str(decode_string_literal(s.text(src)))),
        Expr::Paren { inner, .. } => attr_arg_const(inner, src),
        // Negative literals arrive as `Unary { Neg, Int }` (the nested shape, not
        // a flat `Expr::Neg`); replicate `const_field_init`'s arm or they're missed.
        Expr::Unary {
            op: UnOp::Neg,
            operand,
            ..
        } => match &**operand {
            Expr::Int(s) => Some(Const::Int(-parse_int(s.text(src)), IrType::I64)),
            _ => None,
        },
        // Float/Null/typeof/non-literal args are deferred (§5) → dropped.
        _ => None,
    }
}

/// CA-T1: collect a declaration's `[MyAttr(args), Reflect]` attributes into the
/// RAW per-type list (custom-attributes.md §3.2 Seam 2). Each attribute records
/// its simple (last-path-segment) name (reusing [`attr_simple_name`]) + its
/// const-folded scalar/string ctor args (via [`attr_arg_const`]; non-foldable
/// args are best-effort dropped). Built-in markers (`Reflect`, `AlwaysInclude`,
/// …) are collected here too (raw); CA-T3 skips them at resolution time (they
/// have no backing class), so collection stays uniform and resolution-free. An
/// attribute whose name isn't a path (`None`) is skipped. Order is preserved.
fn collect_attr_data(attrs: &[Attribute], src: &str) -> Vec<AttrDataRaw> {
    attrs
        .iter()
        .filter_map(|a| {
            let name = attr_simple_name(a, src)?.to_string();
            let args = a
                .args
                .iter()
                .filter_map(|e| attr_arg_const(e, src))
                .collect();
            Some(AttrDataRaw { name, args })
        })
        .collect()
}

fn parse_int(text: &str) -> i128 {
    let cleaned: String = text.chars().filter(|c| *c != '_' && *c != '\'').collect();
    let lower = cleaned.to_ascii_lowercase();
    let (radix, digits) = if let Some(h) = lower.strip_prefix("0x") {
        (16, h)
    } else if let Some(b) = lower.strip_prefix("0b") {
        (2, b)
    } else if let Some(o) = lower.strip_prefix("0o") {
        (8, o)
    } else {
        (10, lower.as_str())
    };
    let valid: String = digits.chars().take_while(|c| c.is_digit(radix)).collect();
    i128::from_str_radix(&valid, radix).unwrap_or(0)
}

fn parse_float(text: &str) -> f64 {
    let cleaned: String = text.chars().filter(|c| *c != '_').collect();
    cleaned
        .trim_end_matches(['f', 'F', 'd', 'D'])
        .parse::<f64>()
        .unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::SourceFile;
    use newbf_ir::InstKind;
    use newbf_parser::parse_file;

    /// FV-T1: `$Func` is registered FIRST, so `func_struct == StructId(0)`, it is
    /// named `$Func`, and it has exactly two `Ptr` fields `code`/`target`. This
    /// pins the default-id hazard fix: `func_struct` defaults to `StructId(0)`,
    /// which must genuinely be the `$Func` struct.
    #[test]
    fn func_struct_is_id_zero_with_two_ptr_fields() {
        // `StructTable::build` does not load the corlib prelude itself
        // (`lower_program` does), so an empty file list registers only `$Func`.
        let t = StructTable::build(&[]);
        assert_eq!(t.func_struct, StructId(0), "$Func must be StructId(0)");
        let fd = &t.defs[t.func_struct.0 as usize];
        assert_eq!(fd.name, "$Func");
        assert_eq!(fd.fields.len(), 2, "$Func must have exactly two fields");
        assert_eq!(fd.fields[0].name, "code");
        assert_eq!(fd.fields[0].ty, IrType::Ptr);
        assert_eq!(fd.fields[1].name, "target");
        assert_eq!(fd.fields[1].ty, IrType::Ptr);
        // The well-known name resolves back to the same id.
        assert_eq!(t.by_name.get("$Func").copied(), Some(StructId(0)));
        // It is a value struct.
        assert!(matches!(t.kinds[0], StructKind::Value));
    }

    /// GI-T0 (the first domino, generic-interfaces.md §3.1 / SPRINT-PLAN-4 GI-T0):
    /// after lifting the `td.kind != TypeKind::Interface` conjunct in
    /// `index_generic_decls` (`lower.rs:737`), a generic interface used in a TYPE
    /// POSITION (here a class field of type `IFaceX<int16>`) registers a real
    /// monomorph `IFaceX$i16` whose `kind` is `StructKind::Interface` and which
    /// `ty_of` resolves to `Ref(mono_id)` — NOT the prior unregistered `Ptr`
    /// fallback. This proves only the mono REGISTRATION path; the `imethods` fill
    /// + dispatch are GI-T2/T3 (the mono's itable vecs are empty-but-present here).
    ///
    /// The field-type use is the EXISTING `collect_insts_type` `Member::Field` walk
    /// (`lower.rs:2063`) → `use_in_type` → `record_inst` — NOT Seam B (the `td.bases`
    /// walk, GI-T1, deliberately absent here). So no class base requests the mono;
    /// only the field's type position does. Behavior-neutral by GI-PRE's
    /// standalone-isolation property.
    /// GI-T2 R1 pin (the keystone gate): on a CLEAN inline fixture the minted
    /// mono `IFaceX$i16` carries `imethods == [("GetVal", sig)]` with `T`
    /// resolved through the mono env (`ret == i16`) and `this == Ref(mono_id)`;
    /// the implementing class routes it into `iface_bases` and its vtable holds
    /// `ClassD.GetVal` at the mono's slot base. Seam C': for `IB<T> : IA<T>`, a
    /// class implementing `IB<int16>` also lists `IA$i16`.
    #[test]
    fn gi_t2_mono_interface_imethods_fill_and_links() {
        let src = r#"
            interface IFaceX<T> { T GetVal(); }
            class ClassD : IFaceX<int16> { public int16 GetVal() { return 123; } }
            interface IA<T> { T GetA(); }
            interface IB<T> : IA<T> { T GetB(); }
            class C : IB<int16> {
                public int16 GetA() { return 2; }
                public int16 GetB() { return 3; }
            }
        "#;
        let unit = parse_file(src, FileId(0)).0;
        let files = [SourceFile {
            file: FileId(0),
            src,
            unit: &unit,
            name: "",
        }];
        let t = StructTable::build(&files);
        let x = t.by_name["IFaceX$i16"];
        let im = &t.imethods[x.0 as usize];
        assert_eq!(im.len(), 1, "IFaceX$i16 must have exactly one slot");
        assert_eq!(im[0].0, "GetVal");
        assert_eq!(im[0].1.ret, IrType::I16, "T must resolve through the mono env");
        assert_eq!(im[0].1.params, vec![IrType::Ref(x)], "this must be Ref(mono_id)");

        let d = t.by_name["ClassD"];
        assert!(t.iface_bases[d.0 as usize].contains(&x));
        let slot = t.iface_slot_base[&x];
        assert_eq!(t.vimpls[d.0 as usize][slot], t.methods[d.0 as usize]["GetVal"][0].full_name);

        let (a, b, c) = (t.by_name["IA$i16"], t.by_name["IB$i16"], t.by_name["C"]);
        let names: Vec<&str> = t.imethods[b.0 as usize].iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["GetA", "GetB"], "IB$i16 flattens IA$i16's slot first");
        assert!(t.iface_bases[c.0 as usize].contains(&b));
        assert!(t.iface_bases[c.0 as usize].contains(&a), "Seam C': IA$i16 reaches C");
        let sa = t.iface_slot_base[&a];
        assert!(t.vimpls[c.0 as usize][sa].ends_with("GetA"));
    }

    /// N3 task 1: a GENERIC class implementing a generic interface through its
    /// own param (`Box<U> : IFaceD<U>`). Each class mono routes the template's
    /// bases through its env: `Box$i16 → IFaceD$i16`, `Box$i32 → IFaceD$i32`,
    /// and the inherit chain `C$i16 → [IA$i16, IB$i16]`. Before N3 class monos
    /// got an empty `iface_bases` and the slot was null (a SIGBUS at dispatch).
    #[test]
    fn n3_generic_class_mono_routes_template_iface_bases() {
        let src = r#"
            interface IFaceD<T> { T GetVal(); }
            class Box<U> : IFaceD<U> { U mV; public U GetVal() { return this.mV; } }
            interface IA<T> { T GetA(); }
            interface IB<T> : IA<T> { T GetB(); }
            class C<U> : IB<U> {
                U mV;
                public U GetA() { return this.mV; }
                public U GetB() { return this.mV; }
            }
            class P {
                Box<int16> b1; Box<int32> b2; C<int16> c;
            }
        "#;
        let unit = parse_file(src, FileId(0)).0;
        let files = [SourceFile {
            file: FileId(0),
            src,
            unit: &unit,
            name: "",
        }];
        let t = StructTable::build(&files);
        let (b1, b2) = (t.by_name["Box$i16"], t.by_name["Box$i32"]);
        let (d16, d32) = (t.by_name["IFaceD$i16"], t.by_name["IFaceD$i32"]);
        assert_eq!(t.iface_bases[b1.0 as usize], vec![d16]);
        assert_eq!(t.iface_bases[b2.0 as usize], vec![d32]);
        let slot = t.iface_slot_base[&d16];
        assert_eq!(t.vimpls[b1.0 as usize][slot], t.methods[b1.0 as usize]["GetVal"][0].full_name);
        let (a, b, c) = (t.by_name["IA$i16"], t.by_name["IB$i16"], t.by_name["C$i16"]);
        assert_eq!(t.iface_bases[c.0 as usize], vec![a, b], "base-first flatten");
    }

    /// GI-T1 (Seam B): a class whose only use of `IFaceD<int16>` is its BASE
    /// list requests the `IFaceD$i16` mono in pass 1 (the `td.bases` walk in
    /// `collect_insts_type`). Before GI-T1 nothing walked `td.bases`, so the mono
    /// was never minted. `StructTable::build` runs the `monos2.is_empty()` debug
    /// assert, so building at all proves the request lands in pass 1.
    #[test]
    fn gi_t1_interface_base_requests_mono_in_pass_one() {
        let src = r#"
            interface IFaceD<T> { T GetVal(); }
            class ClassD : IFaceD<int16> { public int16 GetVal() { return 123; } }
        "#;
        let unit = parse_file(src, FileId(0)).0;
        let files = [SourceFile {
            file: FileId(0),
            src,
            unit: &unit,
            name: "",
        }];
        let t = StructTable::build(&files);
        let mono_id = *t
            .by_name
            .get("IFaceD$i16")
            .expect("GI-T1: a class base `IFaceD<int16>` must register `IFaceD$i16`");
        assert!(matches!(t.kinds[mono_id.0 as usize], StructKind::Interface));
        assert!(t.monos.iter().any(|(id, name, _)| *id == mono_id && name == "IFaceD"));
    }

    #[test]
    fn gi_t0_generic_interface_in_type_position_registers_interface_mono() {
        // `int16` mangles to the type code `i16`, so `IFaceX<int16>` → `IFaceX$i16`.
        let src = r#"
            interface IFaceX<T> { T GetVal(); }
            class Holder { public IFaceX<int16> mField; }
        "#;
        let unit = parse_file(src, FileId(0)).0;
        let files = [SourceFile {
            file: FileId(0),
            src,
            unit: &unit,
            name: "",
        }];
        let t = StructTable::build(&files);

        // The mono `IFaceX$i16` is registered (pre-GI-T0 it never entered the map,
        // so `by_name` had no such key and the field's type fell to `Ptr`).
        let mono_id = *t
            .by_name
            .get("IFaceX$i16")
            .expect("GI-T0: a type-position `IFaceX<int16>` must register `IFaceX$i16`");

        // It is minted with `kind = StructKind::Interface` (derived from the
        // template's `TypeKind::Interface` via `struct_kind`, `record_inst`
        // `lower.rs:1781`).
        assert!(
            matches!(t.kinds[mono_id.0 as usize], StructKind::Interface),
            "GI-T0: the mono `IFaceX$i16` must be born with `kinds == Interface`"
        );

        // `ty_of` resolves the registered mono to `Ref(mono_id)` (the
        // `StructKind::Interface => Ref(id)` arm, `lower.rs:654`) — the prior
        // unregistered `Ptr` fallback (`lower_ty_env` `lower.rs:13226`) is gone.
        assert_eq!(
            t.ty_of("IFaceX$i16"),
            Some(IrType::Ref(mono_id)),
            "GI-T0: `IFaceX<int16>` must resolve to Ref(mono_id), not the Ptr fallback"
        );

        // GI-T0 is registration-only: the mono's itable is empty-but-present
        // (the `imethods` fill is Seam C / GI-T2). Confirm no slots yet — this is
        // the "inert until GI-T2" invariant, NOT a dispatch capability.
        // (As of GI-T2 the mono's slots ARE filled from the template at the
        // minted id — `[("GetVal", ..)]`; see `gi_t2_mono_interface_imethods_fill_and_links`.)
        assert_eq!(
            t.imethods[mono_id.0 as usize].len(),
            1,
            "GI-T2: the mono interface's imethods are filled from the template"
        );

        // The generic TEMPLATE `IFaceX<T>` itself gets NO `by_name` id
        // (`register_type_struct` registers only `generic_params.is_empty()` decls,
        // `lower.rs:2599`); only the mono `IFaceX$i16` is a registered type. This
        // pins that the registration is the MONO, not the template.
        assert!(
            t.by_name.get("IFaceX").is_none(),
            "the generic interface TEMPLATE has no standalone id — only the mono does"
        );
    }

    /// CA-T1: `register_type_struct` collects each type's RAW custom-attribute
    /// data into `type_attr_data` (parallel to `defs`), recording each attribute's
    /// simple name + const-folded ctor args. This pins the collection + the int/
    /// str arg folding (`attr_arg_const`): `[MyAttr(42, "x"), Reflect] class C`
    /// records `MyAttr` with `[Int(42, I64), Str("x")]` and `Reflect` with no
    /// args, in order. (Behavior-preserving in CA-T1 — lowering does not read this
    /// yet; CA-T3 resolves the names → dense ids and folds into `TypeMeta`.)
    #[test]
    fn type_attr_data_collects_raw_attributes_with_folded_args() {
        let src = r#"
            [MyAttr(42, "x"), Reflect]
            class C { public int32 mX; }
        "#;
        let unit = parse_file(src, FileId(0)).0;
        let files = [SourceFile {
            file: FileId(0),
            src,
            unit: &unit,
            name: "",
        }];
        let t = StructTable::build(&files);
        let id = *t.by_name.get("C").expect("class C must register");
        // The parallel vector is in lockstep with `defs` (the build-time
        // `debug_assert` also pins this, but assert it explicitly here).
        assert_eq!(
            t.type_attr_data.len(),
            t.defs.len(),
            "type_attr_data must be parallel to defs"
        );
        let attrs = &t.type_attr_data[id.0 as usize];
        assert_eq!(attrs.len(), 2, "C has two attributes (MyAttr, Reflect)");
        // First attribute: MyAttr(42, "x") — an int arg folds to the i64 slot and
        // a string arg folds to Const::Str (decoded).
        assert_eq!(attrs[0].name, "MyAttr");
        assert_eq!(
            attrs[0].args,
            vec![Const::Int(42, IrType::I64), Const::Str("x".to_string())],
            "MyAttr's int/str ctor args fold to Int(42, I64) + Str(\"x\")"
        );
        // Second attribute: the built-in `Reflect` marker — collected raw (no
        // backing class; CA-T3 skips it at resolution), with no args.
        assert_eq!(attrs[1].name, "Reflect");
        assert!(attrs[1].args.is_empty(), "Reflect has no ctor args");
    }

    /// CA-T1: `attr_arg_const` folds the v1 scalar/string arg shapes and drops
    /// everything else. Pins the Int/Bool/Char/Neg/Str arms + the `None` for
    /// deferred (Float/typeof/non-literal) args.
    #[test]
    fn attr_arg_const_folds_scalars_and_strings() {
        let p = |s: &'static str| -> Const {
            // Parse `[A(<arg>)] class _T { }`, then pull the lone attribute arg.
            let src = format!("[A({s})] class _T {{ }}");
            // Leak so the parsed unit's spans (borrowing `src`) stay valid for the
            // duration of this assertion (test-only).
            let src: &'static str = Box::leak(src.into_boxed_str());
            let unit = parse_file(src, FileId(0)).0;
            let td = unit
                .items
                .iter()
                .find_map(|it| match it {
                    Item::Type(td) => Some(td),
                    _ => None,
                })
                .expect("a type decl");
            let arg = &td.attributes[0].args[0];
            attr_arg_const(arg, src).expect("arg must fold")
        };
        assert_eq!(p("7"), Const::Int(7, IrType::I64));
        assert_eq!(p("-3"), Const::Int(-3, IrType::I64), "nested Unary{{Neg}}");
        assert_eq!(p("(5)"), Const::Int(5, IrType::I64), "Paren unwraps");
        assert_eq!(p("true"), Const::Bool(true));
        assert_eq!(p("'a'"), Const::Int('a' as i128, IrType::I64));
        assert_eq!(p("\"hi\""), Const::Str("hi".to_string()));

        // Deferred shapes fold to None (dropped): float + non-literal.
        let none = |s: &'static str| -> Option<Const> {
            let src = format!("[A({s})] class _T {{ }}");
            let src: &'static str = Box::leak(src.into_boxed_str());
            let unit = parse_file(src, FileId(0)).0;
            let td = unit
                .items
                .iter()
                .find_map(|it| match it {
                    Item::Type(td) => Some(td),
                    _ => None,
                })
                .unwrap();
            attr_arg_const(&td.attributes[0].args[0], src)
        };
        assert_eq!(none("1.5"), None, "float arg is deferred → None");
        assert_eq!(none("foo"), None, "non-literal arg → None");
    }

    /// FV-T1 / Risk R5 (C-ABI layout regression): registering `$Func` at id 0 and
    /// adding the (unused) `lower_value_ty` helper must NOT widen C-ABI
    /// function-pointer *fields* to the 16-byte `$Func` struct. `lower_ty_env`'s
    /// `AstType::Function` arm stays bare `Ptr`, so every function-pointer field
    /// of a `BfRtCallbacks`-style table keeps its 8-byte `Ptr` layout. (This
    /// mirrors the real `BfRtCallbacks` in beef-tests/corlib-slice/Runtime.bf,
    /// which is exercised in full by the verify corpus.)
    #[test]
    fn cabi_function_pointer_fields_stay_bare_ptr() {
        let src = r#"
            struct BfRtCallbacksLike {
                function void* (int x) mAlloc;
                function void (void* p) mFree;
                function int (int a, int b) mCombine;
                int32 mTag;
            }
        "#;
        let unit = parse_file(src, FileId(0)).0;
        let files = [SourceFile {
            file: FileId(0),
            src,
            unit: &unit,
            name: "",
        }];
        let t = StructTable::build(&files);
        let id = *t
            .by_name
            .get("BfRtCallbacksLike")
            .expect("test struct must register");
        let def = &t.defs[id.0 as usize];
        // Every `function`-typed field stays a bare `Ptr` (not `Struct(func_struct)`):
        // C-ABI layout unchanged. The trailing `int32` confirms ordinary fields
        // are unaffected.
        let func_fields: Vec<_> = def.fields.iter().filter(|f| f.name != "mTag").collect();
        assert_eq!(func_fields.len(), 3, "three function-pointer fields");
        for f in &func_fields {
            assert_eq!(
                f.ty,
                IrType::Ptr,
                "function-pointer field {} must stay bare Ptr (C-ABI), not $Func",
                f.name
            );
            assert_ne!(
                f.ty,
                IrType::Struct(t.func_struct),
                "field {} must NOT be widened to the $Func value-struct",
                f.name
            );
        }
        let tag = def.fields.iter().find(|f| f.name == "mTag").unwrap();
        assert_eq!(tag.ty, IrType::I32);
    }

    /// FV-T1: the position-gated helper itself. `lower_value_ty` returns the
    /// `$Func` struct for a `function` type, but `lower_ty_env` (used by
    /// fields/casts/externs) still returns bare `Ptr` for the same type.
    #[test]
    fn lower_value_ty_yields_func_struct_only_at_value_positions() {
        let src = "function int (int x) F;";
        // Parse a struct whose single field is a function type, then pull the
        // field's `AstType::Function` back out for the helper comparison.
        let wrapper = "struct W { function int (int x) f; }";
        let unit = parse_file(wrapper, FileId(0)).0;
        let files = [SourceFile {
            file: FileId(0),
            src: wrapper,
            unit: &unit,
            name: "",
        }];
        let t = StructTable::build(&files);
        // Find the `function`-typed field's AST node.
        let fn_ty = unit
            .items
            .iter()
            .find_map(|it| match it {
                Item::Type(td) => td.members.iter().find_map(|m| match m {
                    Member::Field { ty, .. } if matches!(ty, AstType::Function { .. }) => Some(ty),
                    _ => None,
                }),
                _ => None,
            })
            .expect("function-typed field");
        // Value position ⇒ `$Func`; type position (field/cast/extern) ⇒ bare `Ptr`.
        assert_eq!(
            lower_value_ty(fn_ty, wrapper, &t, &[]),
            IrType::Struct(t.func_struct)
        );
        assert_eq!(lower_ty_env(fn_ty, wrapper, &t, &[]), IrType::Ptr);
        let _ = src; // documents the bare type-decl form
    }

    /// FV-T3+T4 / Risk R1 (verify-clean ABI drift): the LLVM backend builds an
    /// indirect call's type from its *args*, so an arity/ABI mismatch through a
    /// function value passes the verifier yet miscompiles. This walks the lowered
    /// `Module.funcs` and asserts the uniform callee ABI invariants the
    /// run-corpus alone otherwise guards:
    ///   - every `$lambda*` and `$mref*` has `param[0].ty == Ptr` (the `$self`),
    ///   - `$Func` is a 2-`Ptr`-field value struct,
    ///   - every `Func$` indirect call (`$mref$` thunk callee) is arity-clean.
    #[test]
    fn lowered_function_values_have_uniform_self_leading_abi() {
        // A program exercising all three producers: a non-capturing lambda, a
        // capturing closure (env), and a static method-ref (thunked), each into a
        // `function`-typed local, plus a generic HOF call through the value.
        let src = r#"
            class Mathx { public static int32 Square(int32 x) { return x * x; } }
            class Program {
                public static int32 Main() {
                    int32 b = 10;
                    function int32(int32) plain = x => x + 1;
                    function int32(int32) capt  = a => a + b;
                    function int32(int32) sref  = Mathx.Square;
                    return plain(1) + capt(2) + sref(3);
                }
            }
        "#;
        let (unit, _pd) = parse_file(src, FileId(0));
        let files = [SourceFile {
            file: FileId(0),
            src,
            unit: &unit,
            name: "",
        }];
        let program = crate::analyze(&files);
        let module = lower_program(&files, &program);

        // `$Func` is a 2-`Ptr`-field value struct.
        let func_def = module
            .structs
            .iter()
            .find(|s| s.name == "$Func")
            .expect("$Func struct present in module");
        assert_eq!(func_def.fields.len(), 2, "$Func has exactly two fields");
        assert!(
            func_def.fields.iter().all(|f| f.ty == IrType::Ptr),
            "$Func fields must both be Ptr"
        );

        // Every emitted lambda/method-ref-thunk leads with a `Ptr` `$self`.
        let mut saw_lambda = false;
        let mut saw_mref = false;
        for f in &module.funcs {
            if f.name.starts_with("$lambda") {
                saw_lambda = true;
                assert!(
                    !f.params.is_empty() && f.params[0].ty == IrType::Ptr,
                    "{}: param[0] must be the Ptr $self",
                    f.name
                );
            }
            if f.name.starts_with("$mref") {
                saw_mref = true;
                assert!(
                    !f.params.is_empty() && f.params[0].ty == IrType::Ptr,
                    "{}: param[0] must be the Ptr $self",
                    f.name
                );
            }
        }
        assert!(saw_lambda, "expected at least one $lambda* function");
        assert!(saw_mref, "expected the $mref$ thunk for Mathx.Square");
    }

    /// FV-T6 (inline lambda in call-arg position): an inline lambda written
    /// directly as a generic-HOF arg (`xs.Map<int32>(x => x + 1)`) with NO
    /// declared `function`-typed local must still (a) be COLLECTED a `$lambdaN`
    /// symbol (T6a's pre-pass walk of call args) and emitted as a free function —
    /// NOT lowered to `undef` — and (b) bind its body param at the RESOLVED
    /// callee param type (T6b: `function int32(int32)`'s `int32`), so the emitted
    /// `$lambdaN($self: Ptr, x: i32)` is `$self`-leading with `x : I32`. The
    /// run-corpus (`lambda_direct_arg.bf`) gates the behavior; this pins the ABI.
    #[test]
    fn fv_t6_inline_arg_lambda_emits_with_targeted_params() {
        let src = r#"
            class Program {
                public static int32 Main() {
                    List<int32> xs = new List<int32>();
                    xs.Add(1);
                    // INLINE lambda — no `function`-typed local supplies its type.
                    List<int32> ys = xs.Map<int32>(x => x + 1);
                    return ys.Fold<int32>(0, (acc, x) => acc + x);
                }
            }
        "#;
        let (unit, _pd) = parse_file(src, FileId(0));
        let files = [SourceFile {
            file: FileId(0),
            src,
            unit: &unit,
            name: "",
        }];
        let program = crate::analyze(&files);
        let module = lower_program(&files, &program);

        // The single-param inline `Map` lambda must be emitted as a `$lambdaN`
        // function whose param[0] is the Ptr `$self` and param[1] is the
        // target-typed `x : i32` — proving T6a collected it and T6b typed it.
        let one_param_lambda = module
            .funcs
            .iter()
            .filter(|f| f.name.starts_with("$lambda"))
            .find(|f| f.params.len() == 2)
            .expect("an inline 1-param ($self + x) lambda was emitted (not undef)");
        assert_eq!(
            one_param_lambda.params[0].ty,
            IrType::Ptr,
            "{}: param[0] must be the Ptr $self",
            one_param_lambda.name
        );
        assert_eq!(
            one_param_lambda.params[1].ty,
            IrType::I32,
            "{}: inline lambda's `x` must be target-typed to the callee param (i32)",
            one_param_lambda.name
        );
    }

    /// IT-T2 data-shape gate (itables.md §8): `fill_iface_members` /
    /// `collect_iface_bases` populate the interface tables correctly.
    ///   - `imethods[IShape]` lists exactly its one instance slot `("Area", _)`;
    ///   - a class implementing `IShape` has `IShape` in `iface_bases`;
    ///   - a VALUE STRUCT listing an interface base has EMPTY `iface_bases`
    ///     (boxing out of scope — it gets no itable slots);
    ///   - `interface IB : IA` yields `imethods[IB]` starting with IA's methods,
    ///     and a class implementing IB has IA flattened into its `iface_bases`;
    ///   - `static` and generic interface methods do NOT consume a slot.
    #[test]
    fn it_t2_iface_tables_shape() {
        let src = r#"
            interface IA { int32 Ay(); }
            interface IShape : IA {
                int32 Area();
                static int32 Sides();
                T Cast<T>();
            }
            interface IB : IA { int32 Bee(); }
            class Square : IShape {
                public int32 Ay() { return 1; }
                public int32 Area() { return 9; }
            }
            class Both : IB {
                public int32 Ay() { return 2; }
                public int32 Bee() { return 3; }
            }
            struct V : IShape {
                public int32 Ay() { return 4; }
                public int32 Area() { return 5; }
            }
        "#;
        let unit = parse_file(src, FileId(0)).0;
        let files = [SourceFile {
            file: FileId(0),
            src,
            unit: &unit,
            name: "",
        }];
        let t = StructTable::build(&files);
        let id = |n: &str| *t.by_name.get(n).unwrap_or_else(|| panic!("{n} must register"));
        let ia = id("IA");
        let ishape = id("IShape");
        let ib = id("IB");
        let square = id("Square");
        let both = id("Both");
        let v = id("V");

        // Interfaces register as `Interface`-kind, classes as `Ref`, value
        // struct as `Value`.
        assert!(matches!(t.kinds[ishape.0 as usize], StructKind::Interface));
        assert!(matches!(t.kinds[square.0 as usize], StructKind::Ref));
        assert!(matches!(t.kinds[v.0 as usize], StructKind::Value));

        // `imethods[IShape]` = base-first: IA's "Ay" then own "Area". The
        // `static Sides()` and generic `Cast<T>()` are filtered out (no slot).
        let ishape_m: Vec<&str> = t.imethods[ishape.0 as usize]
            .iter()
            .map(|(n, _)| n.as_str())
            .collect();
        assert_eq!(
            ishape_m,
            vec!["Ay", "Area"],
            "IShape slots: base IA.Ay first, then own Area; static/generic excluded"
        );
        // The slot sig is this-leading on the interface id, returning int32.
        let area_sig = &t.imethods[ishape.0 as usize]
            .iter()
            .find(|(n, _)| n == "Area")
            .unwrap()
            .1;
        assert_eq!(area_sig.params.first().copied(), Some(IrType::Ref(ishape)));
        assert!(area_sig.is_instance);
        assert_eq!(area_sig.ret, IrType::I32);

        // `imethods[IA]` is just its own "Ay" slot.
        let ia_m: Vec<&str> = t.imethods[ia.0 as usize]
            .iter()
            .map(|(n, _)| n.as_str())
            .collect();
        assert_eq!(ia_m, vec!["Ay"]);

        // `imethods[IB]` (IB : IA) starts with IA's methods, then its own.
        let ib_m: Vec<&str> = t.imethods[ib.0 as usize]
            .iter()
            .map(|(n, _)| n.as_str())
            .collect();
        assert_eq!(ib_m, vec!["Ay", "Bee"], "IB lists base IA.Ay first");

        // All these interface methods are abstract → `idefaults` all `None`.
        assert!(
            t.idefaults[ishape.0 as usize].iter().all(|d| d.is_none()),
            "abstract interface methods have no default symbol"
        );
        assert_eq!(
            t.idefaults[ishape.0 as usize].len(),
            t.imethods[ishape.0 as usize].len(),
            "idefaults parallels imethods"
        );

        // A class implementing IShape has IShape (and its base IA) flattened in.
        assert!(
            t.iface_bases[square.0 as usize].contains(&ishape),
            "Square.iface_bases must contain IShape"
        );
        assert!(
            t.iface_bases[square.0 as usize].contains(&ia),
            "IShape : IA ⇒ IA flattened into Square.iface_bases"
        );
        // Base-first ordering: IA before IShape.
        let sq_pos_ia = t.iface_bases[square.0 as usize]
            .iter()
            .position(|x| *x == ia);
        let sq_pos_ishape = t.iface_bases[square.0 as usize]
            .iter()
            .position(|x| *x == ishape);
        assert!(sq_pos_ia < sq_pos_ishape, "IA flattened before IShape");

        // A class implementing IB (IB : IA) has IA flattened into iface_bases.
        assert!(
            t.iface_bases[both.0 as usize].contains(&ib)
                && t.iface_bases[both.0 as usize].contains(&ia),
            "Both.iface_bases must contain IB and (flattened) IA"
        );

        // A VALUE STRUCT listing an interface base has EMPTY iface_bases.
        assert!(
            t.iface_bases[v.0 as usize].is_empty(),
            "value struct V gets no itable iface_bases (boxing out of scope)"
        );
    }

    /// IT-T2: a default (bodied) interface method is recorded in `imethods` with
    /// a non-`None` `idefaults` symbol, an abstract one with `None`; and defaults
    /// must NOT leak into `methods[iface]` (a class calling a default it overrides
    /// would otherwise resolve to a wrong direct call). Explicit interface impls
    /// land in `explicit_impls`.
    #[test]
    fn it_t2_defaults_and_explicit_impls() {
        let src = r#"
            interface IGreet {
                int32 Abstract();
                int32 Default() { return 100; }
            }
            class C : IGreet {
                public int32 Abstract() { return 1; }
                int32 IGreet.Explicit() { return 7; }
            }
        "#;
        let unit = parse_file(src, FileId(0)).0;
        let files = [SourceFile {
            file: FileId(0),
            src,
            unit: &unit,
            name: "",
        }];
        let t = StructTable::build(&files);
        let igreet = *t.by_name.get("IGreet").expect("IGreet registers");
        let c = *t.by_name.get("C").expect("C registers");

        // Both methods take a slot; abstract → None, default → Some(symbol).
        let names: Vec<&str> = t.imethods[igreet.0 as usize]
            .iter()
            .map(|(n, _)| n.as_str())
            .collect();
        assert!(names.contains(&"Abstract") && names.contains(&"Default"));
        for (k, (n, _)) in t.imethods[igreet.0 as usize].iter().enumerate() {
            let df = &t.idefaults[igreet.0 as usize][k];
            if n == "Abstract" {
                assert!(df.is_none(), "abstract method has no default symbol");
            } else if n == "Default" {
                assert_eq!(
                    df.as_deref(),
                    Some("IGreet.Default"),
                    "default method records its {{prefix}}{{name}} symbol"
                );
            }
        }

        // Defaults must NOT be in `methods[iface]` (kept empty for interfaces).
        assert!(
            t.methods[igreet.0 as usize].is_empty(),
            "interface methods (incl. defaults) must not enter methods[iface]"
        );

        // The explicit impl `IGreet.Explicit` is recorded for (C, IGreet, name).
        assert!(
            t.explicit_impls
                .contains_key(&(c, igreet, "Explicit".to_string())),
            "explicit interface impl recorded in explicit_impls"
        );
    }

    /// IT-T3 composition gate (itables.md §8): `apply_itables` lays each
    /// implemented interface's methods into the class vtable at the global
    /// per-interface slot base.
    ///   - `Square` (no `virtual` of its own) gets a NON-EMPTY `vimpls` with its
    ///     `Area` impl symbol at `iface_slot_base[IShape]` (RF-T2: every
    ///     `StructKind::Ref` gets a ClassVData global regardless, but this still
    ///     proves the interface-only class's vtable array is non-empty);
    ///   - `iface_slot_base[I] >= N` (the global class-vtable max) — the bounds
    ///     keystone that keeps no interface block overlapping a class block;
    ///   - `class C : Base, IFace` whose `IFace.M` is satisfied PURELY by an
    ///     inherited `Base.M` resolves the slot to Base's symbol;
    ///   - each implementer's `vimpls` is grown to cover its highest used slot.
    #[test]
    fn it_t3_compose_itables() {
        let src = r#"
            interface IShape { int32 Area(); }
            class Square : IShape { public int32 Area() { return 9; } }

            interface IFace { int32 M(); }
            class Base { public int32 M() { return 5; } }
            class Derived : Base, IFace { }

            // A class with REAL virtual slots, so the global class-vtable max N is
            // non-zero — forcing every interface block strictly beyond it.
            class Animal { public virtual int32 Speak() { return 1; } }
        "#;
        let unit = parse_file(src, FileId(0)).0;
        let files = [SourceFile {
            file: FileId(0),
            src,
            unit: &unit,
            name: "",
        }];
        let t = StructTable::build(&files);
        let id = |n: &str| *t.by_name.get(n).unwrap_or_else(|| panic!("{n} must register"));
        let ishape = id("IShape");
        let square = id("Square");
        let iface = id("IFace");
        let derived = id("Derived");

        // The global class-vtable max N is the longest CLASS VIRTUAL block. After
        // `apply_itables` grows `vimpls` with appended interface slots, the
        // pre-itable class block length is recoverable as `vslots[c].len()`
        // (`apply_itables` only ever grows `vimpls`, never `vslots`). Every
        // interface slot base must sit at or beyond this N (the bounds keystone).
        let n = t.vslots.iter().map(|m| m.len()).max().unwrap_or(0);
        assert!(n >= 1, "Animal contributes at least one virtual slot, so N >= 1");
        for (&i, &b) in &t.iface_slot_base {
            assert!(
                b >= n,
                "iface_slot_base[{}] = {b} must be >= N = {n} (class-block bound)",
                i.0
            );
        }

        // Square has NO virtual of its own, yet `apply_itables` gives it a
        // non-empty vimpls — so its `Square.$cvdata` ClassVData global carries a
        // non-empty `[N x ptr]` vtable array (RF-T2 `emit_classvdata`).
        let sq_base = t.iface_slot_base[&ishape];
        assert!(
            !t.vimpls[square.0 as usize].is_empty(),
            "interface-only class Square gets a non-empty vimpls (vtable global emitted)"
        );
        // The `Area` slot is the first (only) `imethods[IShape]` entry, at base+0.
        let area_idx = t.imethods[ishape.0 as usize]
            .iter()
            .position(|(n, _)| n == "Area")
            .expect("IShape has an Area slot");
        assert_eq!(
            t.vimpls[square.0 as usize][sq_base + area_idx],
            "Square.Area",
            "Square.Area impl symbol sits at iface_slot_base[IShape] + Area index"
        );
        // The vimpls is grown to cover that slot (and any null-padded gap below it).
        assert!(
            t.vimpls[square.0 as usize].len() > sq_base + area_idx,
            "Square.vimpls grown to cover its highest used iface slot"
        );

        // `Derived : Base, IFace` — IFace.M is satisfied by INHERITED Base.M
        // (apply_inheritance ran first), so the slot resolves to Base's symbol.
        let if_base = t.iface_slot_base[&iface];
        let m_idx = t.imethods[iface.0 as usize]
            .iter()
            .position(|(n, _)| n == "M")
            .expect("IFace has an M slot");
        // The symbol Base.M lowered to (inherited into Derived's methods table).
        let base_m_sym = t.methods[derived.0 as usize]
            .get("M")
            .and_then(|c| c.first())
            .map(|s| s.full_name.clone())
            .expect("Derived inherits Base.M into its methods table");
        assert_eq!(base_m_sym, "Base.M", "inherited method keeps Base's symbol");
        assert_eq!(
            t.vimpls[derived.0 as usize][if_base + m_idx],
            base_m_sym,
            "Derived's IFace.M slot resolves to the inherited Base.M symbol"
        );

        // No interface block overlaps a class virtual block: every used iface
        // slot index is >= the class's own virtual-slot count (`vslots.len()`),
        // so an interface impl never overwrites a class virtual slot.
        for &cls in &[square, derived] {
            let class_block = t.vslots[cls.0 as usize].len();
            for ifid in &t.iface_bases[cls.0 as usize] {
                assert!(
                    t.iface_slot_base[ifid] >= class_block,
                    "iface block for class {} sits beyond its virtual block",
                    cls.0
                );
            }
        }
    }

    /// TA-1: `arg_is_pending` classifies exactly the target-typed dot-forms whose
    /// `IrType` is unknown without a target. The pending shapes (`.X`, `.{ … }`,
    /// `.(args)`, `.Case(args)`) are `true`; ordinary exprs, `ref x`, a bare
    /// `Expr::Tuple`, and a *qualified* `Enum.Case(args)` are `false`. The check is
    /// purely syntactic, so the `Expr`s are built directly (no parser dependency).
    #[test]
    fn arg_is_pending_classifies_dot_forms() {
        let f = FileId(0);
        // A dummy span; `arg_is_pending` is structural and never reads the text.
        let sp = Span::new(f, 0, 0);
        let dot = || Box::new(Expr::DotIdent { span: sp, name: sp });

        // `.X` — bare dot-case → pending.
        let bare_case = Expr::DotIdent { span: sp, name: sp };
        // `.{ … }` — DotIdent-based initializer → pending.
        let dot_init = Expr::Initializer {
            span: sp,
            base: dot(),
            entries: vec![],
        };
        // `.(args)` — ctor shorthand, callee is a `DotIdent` → pending.
        let dot_ctor = Expr::Call {
            span: sp,
            callee: dot(),
            args: vec![],
        };
        // `.Some(40)` — case call, callee is a `DotIdent` → pending (covers the
        // ambiguous `.Case(payload)` the param type is needed to resolve).
        let dot_case_call = Expr::Call {
            span: sp,
            callee: dot(),
            args: vec![Expr::Int(sp)],
        };

        assert!(arg_is_pending(&bare_case, ""), ".X is pending");
        assert!(arg_is_pending(&dot_init, ""), ".{{ … }} is pending");
        assert!(arg_is_pending(&dot_ctor, ""), ".(args) is pending");
        assert!(arg_is_pending(&dot_case_call, ""), ".Some(40) is pending");

        // An ordinary expression → concrete.
        let ordinary = Expr::Ident(sp);
        // `ref x` — a `Prefix`; never wraps a pending form (no lvalue) → concrete.
        let ref_x = Expr::Prefix {
            span: sp,
            kw: PrefixKw::Ref,
            qualifier: None,
            operand: Box::new(Expr::Ident(sp)),
        };
        // A bare tuple `(a, b)` → concrete for the first slice (§3.6).
        let tuple = Expr::Tuple {
            span: sp,
            elems: vec![Expr::Int(sp), Expr::Int(sp)],
        };
        // A *qualified* `Enum.Case(40)` — callee is a `Member`, not a `DotIdent`;
        // it has a concrete base and resolves without a target → concrete.
        let qualified_enum = Expr::Call {
            span: sp,
            callee: Box::new(Expr::Member {
                span: sp,
                base: Box::new(Expr::Ident(sp)),
                name: sp,
                conditional: false,
            }),
            args: vec![Expr::Int(sp)],
        };

        assert!(!arg_is_pending(&ordinary, ""), "an Ident is concrete");
        assert!(!arg_is_pending(&ref_x, ""), "ref x is concrete");
        assert!(!arg_is_pending(&tuple, ""), "a bare tuple is concrete");
        assert!(
            !arg_is_pending(&qualified_enum, ""),
            "a qualified Enum.Case(args) is concrete"
        );
    }

    // ---- TA-2: shape-gated partial resolution (`pick_overload_partial`) --------

    /// A static `MethodSig` with explicit param types `params` (no `this`),
    /// returning `void`. The symbol doubles as the candidate's identity in the
    /// assertions below.
    fn sig(name: &str, params: &[IrType]) -> MethodSig {
        MethodSig {
            full_name: name.to_string(),
            ret: IrType::Void,
            params: params.to_vec(),
            is_instance: false,
            variadic: None,
            param_fn_sigs: Vec::new(),
            defaults: Vec::new(),
        }
    }

    /// (a) `pick_overload` (now a thin wrapper over `pick_overload_partial` with
    /// all-`Concrete` shapes) preserves the old behavior on a representative
    /// spread: exact-type preference, same-category vs unrelated, arity gating,
    /// and the variadic penalty/tie-break. For each case the wrapper's pick must
    /// equal a direct `pick_overload_partial` call with the same shapes, proving
    /// the delegation is identity on concrete args.
    #[test]
    fn pick_overload_wrapper_matches_partial_on_concrete() {
        let st = StructTable::default();
        let concrete = |tys: &[IrType]| -> Vec<ArgShape> {
            tys.iter().map(|t| ArgShape::Concrete(*t)).collect()
        };
        // Exact width beats same-category: an i32 arg prefers the i32 overload.
        let cands = vec![sig("M_i64", &[IrType::I64]), sig("M_i32", &[IrType::I32])];
        let tys = [IrType::I32];
        let picked = pick_overload(&cands, &tys, false).map(|s| s.full_name.as_str());
        assert_eq!(picked, Some("M_i32"), "exact-width overload wins");
        assert_eq!(
            picked,
            pick_overload_partial(&cands, &concrete(&tys), false, &st)
                .map(|s| s.full_name.as_str()),
            "wrapper == partial (exact width)",
        );

        // Same-category (int↔int) beats unrelated (a pointer-ish Ref): an int arg
        // routes to the int overload, not the reference one.
        let cands = vec![sig("M_ref", &[IrType::Ref(StructId(9))]), sig("M_int", &[IrType::I64])];
        let tys = [IrType::I32];
        let picked = pick_overload(&cands, &tys, false).map(|s| s.full_name.as_str());
        assert_eq!(picked, Some("M_int"), "same-category int overload wins");
        assert_eq!(
            picked,
            pick_overload_partial(&cands, &concrete(&tys), false, &st)
                .map(|s| s.full_name.as_str()),
            "wrapper == partial (category)",
        );

        // Arity: a 2-param candidate is ineligible for a 1-arg call.
        let cands = vec![sig("M2", &[IrType::I64, IrType::I64]), sig("M1", &[IrType::I64])];
        let tys = [IrType::I64];
        assert_eq!(
            pick_overload(&cands, &tys, false).map(|s| s.full_name.as_str()),
            Some("M1"),
            "arity selects the 1-param overload",
        );

        // Variadic penalty: an exact non-variadic overload beats a variadic one
        // for the same arg count (tie broken by the variadic's flat penalty).
        let mut variadic = sig("M_var", &[IrType::I64]);
        variadic.variadic = Some(IrType::I64);
        let cands = vec![variadic, sig("M_exact", &[IrType::I64])];
        let tys = [IrType::I64];
        let picked = pick_overload(&cands, &tys, false).map(|s| s.full_name.as_str());
        assert_eq!(picked, Some("M_exact"), "exact overload beats variadic on a tie");
        assert_eq!(
            picked,
            pick_overload_partial(&cands, &concrete(&tys), false, &st)
                .map(|s| s.full_name.as_str()),
            "wrapper == partial (variadic penalty)",
        );

        // Instance candidates are ineligible at a non-member site (`members=false`).
        let mut inst = sig("M_inst", &[IrType::Ref(StructId(1)), IrType::I64]);
        inst.is_instance = true;
        let cands = vec![inst, sig("M_static", &[IrType::I64])];
        let tys = [IrType::I64];
        assert_eq!(
            pick_overload(&cands, &tys, false).map(|s| s.full_name.as_str()),
            Some("M_static"),
            "instance candidate skipped at a this-less site",
        );
    }

    /// (b) A pending `.(args)` (ctor) slot picks the struct-typed overload and
    /// DISQUALIFIES a primitive-typed candidate. `.(…)` is compatible only with a
    /// value `Struct(_)` param; an `int` param incompatible → that candidate is
    /// removed, so the only survivor is the struct overload.
    #[test]
    fn pending_ctor_picks_struct_disqualifies_primitive() {
        let st = StructTable::default();
        let vec2 = IrType::Struct(StructId(7));
        // Registered primitive-first, so a *non*-disqualifying resolver would wrongly
        // keep it; the shape gate must drop it and choose the struct overload.
        let cands = vec![sig("M_int", &[IrType::I64]), sig("M_vec2", &[vec2])];
        let shapes = [ArgShape::Pending(PendingKind::Ctor)];
        assert_eq!(
            pick_overload_partial(&cands, &shapes, false, &st).map(|s| s.full_name.as_str()),
            Some("M_vec2"),
            ".(args) routes to the struct param, never the primitive",
        );

        // With *only* a primitive candidate, the pending `.(…)` disqualifies it and
        // resolution fails (None) — better than silently picking a primitive slot.
        let only_int = vec![sig("M_int", &[IrType::I64])];
        assert_eq!(
            pick_overload_partial(&only_int, &shapes, false, &st).map(|s| s.full_name.as_str()),
            None,
            "a lone primitive candidate is disqualified by a .(…) pending slot",
        );
    }

    /// (c) The wrong-pick guard (correctness blocker #2): `M(Vec2,int)` vs
    /// `M(Vec3,int)` called as `M(.(…), 5)`, plus a decoy `M(int,int)`. The pending
    /// `.(…)` in slot 0 disqualifies `M(int,int)` (primitive first param), so
    /// resolution can NEVER back-fill the construction against a primitive. Between
    /// the two struct candidates the shape gate ties (both `Struct`), so the
    /// first-registered wins — but either way the slot-0 param is a `Struct`, so a
    /// `.(…)` arg is never miscompiled into a primitive slot.
    #[test]
    fn pending_ctor_wrong_pick_guard_backfills_a_struct() {
        let st = StructTable::default();
        let vec2 = IrType::Struct(StructId(3));
        let vec3 = IrType::Struct(StructId(4));
        // Decoy primitive-first candidate registered FIRST (the dangerous case: a
        // loose gate would keep it and miscompile the `.(…)` into an int slot).
        let cands = vec![
            sig("M_int_int", &[IrType::I64, IrType::I64]),
            sig("M_vec2_int", &[vec2, IrType::I64]),
            sig("M_vec3_int", &[vec3, IrType::I64]),
        ];
        let shapes = [
            ArgShape::Pending(PendingKind::Ctor),
            ArgShape::Concrete(IrType::I64),
        ];
        let picked = pick_overload_partial(&cands, &shapes, false, &st)
            .expect("a struct candidate must resolve");
        assert_ne!(
            picked.full_name, "M_int_int",
            "the .(…) slot must NOT resolve to the primitive-first candidate",
        );
        // The slot-0 param of the pick is a struct (never a primitive) — the
        // anti-miscompile invariant.
        assert!(
            matches!(picked.params[0], IrType::Struct(_)),
            "the pending .(…) back-fills against a Struct param, not a primitive",
        );
        // First-registered struct candidate wins the all-struct tie.
        assert_eq!(picked.full_name, "M_vec2_int", "first-registered struct tie");
    }

    /// (d) A pending `.Case` slot is compatible only with the payload enum whose
    /// case set contains the named case. `OptA` owns `Some`; `EitherB` owns `Left`
    /// (not `Some`). `.Some` resolves to the `OptA` param, disqualifying the
    /// `EitherB` overload (case absent) and the `int` overload (not an enum struct).
    #[test]
    fn pending_enum_case_gates_on_case_set() {
        let mut st = StructTable::default();
        let opt_a = StructId(11);
        let either_b = StructId(12);
        // Minimal payload-enum case tables: only the case *names* matter to the gate.
        st.enum_cases.insert(
            opt_a,
            vec![
                ("Some".to_string(), 0, vec![IrType::I32]),
                ("None".to_string(), 1, vec![]),
            ],
        );
        st.enum_cases.insert(
            either_b,
            vec![
                ("Left".to_string(), 0, vec![IrType::I32]),
                ("Right".to_string(), 1, vec![IrType::I32]),
            ],
        );
        let cands = vec![
            sig("M_int", &[IrType::I64]),
            sig("M_either", &[IrType::Struct(either_b)]),
            sig("M_opt", &[IrType::Struct(opt_a)]),
        ];
        let some = [ArgShape::Pending(PendingKind::EnumCase("Some"))];
        assert_eq!(
            pick_overload_partial(&cands, &some, false, &st).map(|s| s.full_name.as_str()),
            Some("M_opt"),
            ".Some routes to the enum whose case set contains Some",
        );
        // A case owned by NEITHER enum disqualifies both enum candidates and the
        // int one → no resolution (never a silent wrong pick).
        let missing = [ArgShape::Pending(PendingKind::EnumCase("Nope"))];
        assert_eq!(
            pick_overload_partial(&cands, &missing, false, &st).map(|s| s.full_name.as_str()),
            None,
            "a case owned by no candidate enum disqualifies every candidate",
        );
    }

    /// `pending_kind` classifies the three pending shapes (the companion to
    /// `arg_is_pending`): `.(args)` → `Ctor`, `.{ … }` → `Initializer`, bare
    /// `.Case` and `.Case(payload)` → `EnumCase(name)`; a concrete expr → `None`.
    /// Pinned because the shape gate keys off these kinds.
    #[test]
    fn pending_kind_classifies_each_shape() {
        let src = ". Vec2 Some";
        let f = FileId(0);
        // Spans into `src`: "." at 0..1, "Vec2" at 2..6 (unused), "Some" at 7..11.
        let dot_name = Span::new(f, 0, 1);
        let some_name = Span::new(f, 7, 11);
        let sp = Span::new(f, 0, 0);

        // `.(args)` — callee DotIdent named "."
        let dot_ctor = Expr::Call {
            span: sp,
            callee: Box::new(Expr::DotIdent { span: sp, name: dot_name }),
            args: vec![],
        };
        assert_eq!(pending_kind(&dot_ctor, src), Some(PendingKind::Ctor));

        // `.{ … }` — DotIdent-based initializer
        let dot_init = Expr::Initializer {
            span: sp,
            base: Box::new(Expr::DotIdent { span: sp, name: dot_name }),
            entries: vec![],
        };
        assert_eq!(pending_kind(&dot_init, src), Some(PendingKind::Initializer));

        // `.Some(payload)` — callee DotIdent named a case
        let dot_case_call = Expr::Call {
            span: sp,
            callee: Box::new(Expr::DotIdent { span: sp, name: some_name }),
            args: vec![Expr::Int(sp)],
        };
        assert_eq!(
            pending_kind(&dot_case_call, src),
            Some(PendingKind::EnumCase("Some")),
        );

        // bare `.Some`
        let bare = Expr::DotIdent { span: sp, name: some_name };
        assert_eq!(pending_kind(&bare, src), Some(PendingKind::EnumCase("Some")));

        // A concrete expression → None (stays in lockstep with arg_is_pending).
        assert_eq!(pending_kind(&Expr::Ident(sp), src), None);
    }

    /// MX-T2: `collect_mixins` records every declared mixin into `t.mixins`
    /// (keyed by name) with the right owner, `src_file`, and gate flags
    /// (`has_lambda_or_localfn`, `yields_place`, generic). This pins the MX-T2
    /// acceptance: a known mixin lands with correct source + flags so MX-T3 can
    /// splice it. Collection only — nothing is expanded.
    #[test]
    fn mx_t2_collects_mixins_with_owner_src_and_gate_flags() {
        // A condensed mirror of `feature-suite/src/Mixins.bf`'s shapes:
        //   - `MixNums`     — block-trailing-yield (`(a<<8)|b`), NOT a place.
        //   - `MixA`        — `var` param, statement body (write-through).
        //   - `MixB`        — a local fn `AddIt()` inside → has_lambda_or_localfn.
        //   - `MixC`        — `var` param, block-trailing value yield.
        //   - `GetRef`      — block-trailing `ref a` → yields_place.
        //   - `Lam`         — a lambda in the body → has_lambda_or_localfn.
        //   - `CircularMixin<T>` — generic (generic_params non-empty).
        //   - `AppendAndNullify` — a LOCAL mixin (Stmt::MixinDecl) → owner None.
        let src = r#"
            class Owner {
                static mixin MixNums(int a, int b) { (a << 8) | b }
                mixin MixA(var addTo) { mA += addTo; }
                mixin MixB(var addTo) {
                    void AddIt() { mA += addTo; }
                    AddIt();
                }
                static mixin MixC(var val) { val + sA }
                static mixin GetRef(var a) { a += 1000; ref a }
                static mixin Lam() {
                    function void() f = () => { };
                    f();
                }
                public static mixin CircularMixin<T>(T value) { 10 }

                static void Host() {
                    mixin AppendAndNullify(String str) {
                        str.Append("B");
                        str = null;
                    }
                    AppendAndNullify!(str0);
                }
            }
        "#;
        let unit = parse_file(src, FileId(0)).0;
        let files = [SourceFile {
            file: FileId(0),
            src,
            unit: &unit,
            name: "",
        }];
        let t = StructTable::build(&files);

        // The owning type's id, so we can assert member-mixin ownership.
        let owner_id = *t.by_name.get("Owner").expect("Owner type registered");

        // Every member mixin landed in the registry keyed by its NAME.
        for name in ["MixNums", "MixA", "MixB", "MixC", "GetRef", "Lam", "CircularMixin"] {
            assert!(
                t.mixins.contains_key(name),
                "member mixin `{name}` must be collected"
            );
        }
        // The LOCAL mixin landed too (collected from a method body).
        assert!(
            t.mixins.contains_key("AppendAndNullify"),
            "local mixin must be collected"
        );

        // A single-file program: every mixin's `src_file` indexes srcs[0].
        assert_eq!(t.srcs.len(), 1, "one source file → one owned src copy");
        for defs in t.mixins.values() {
            for d in defs {
                assert_eq!(d.src_file, 0, "{}: src_file indexes srcs[0]", d.name);
            }
        }

        // Helper: the (single) overload of a known mixin name.
        let only = |name: &str| -> &MixinDef {
            let v = t.mixins.get(name).unwrap();
            assert_eq!(v.len(), 1, "`{name}` has exactly one overload here");
            &v[0]
        };

        // --- owner: member mixins own the declaring type; the local one is None.
        assert_eq!(only("MixNums").owner, Some(owner_id), "member mixin owner");
        assert_eq!(
            only("AppendAndNullify").owner,
            None,
            "local mixin is owner-less"
        );

        // --- generic flag: CircularMixin<T> is generic; MixNums is not.
        assert_eq!(
            only("CircularMixin").generic_params,
            vec!["T".to_string()],
            "generic mixin records its type-param names"
        );
        assert!(
            only("MixNums").generic_params.is_empty(),
            "non-generic mixin has no generic params"
        );

        // --- has_lambda_or_localfn: MixB (local fn) and Lam (lambda) are gated;
        //     MixNums/MixC/GetRef are not.
        assert!(
            only("MixB").has_lambda_or_localfn,
            "MixB's inner `void AddIt()` trips the local-fn gate"
        );
        assert!(
            only("Lam").has_lambda_or_localfn,
            "Lam's lambda body trips the lambda gate"
        );
        assert!(
            !only("MixNums").has_lambda_or_localfn,
            "a plain block-yield mixin has no lambda/local-fn"
        );

        // --- yields_place: GetRef's trailing `ref a` is a place; MixNums' and
        //     MixC's trailing bare value are not.
        assert!(
            only("GetRef").yields_place,
            "GetRef's trailing `ref a` yields a place"
        );
        assert!(
            !only("MixNums").yields_place,
            "MixNums' trailing `(a<<8)|b` is a value, not a place"
        );
        assert!(
            !only("MixC").yields_place,
            "MixC's trailing `val + sA` is a value, not a place"
        );

        // --- param kinds: `var` → VarInfer (ty None); a declared-type param →
        //     ByValue (ty Some).
        let mixc = only("MixC");
        assert_eq!(mixc.params.len(), 1);
        assert_eq!(mixc.params[0].name, "val");
        assert_eq!(mixc.params[0].kind, MixinParamKind::VarInfer);
        assert!(mixc.params[0].ty.is_none(), "a var param has no declared type");

        let mixnums = only("MixNums");
        assert_eq!(mixnums.params.len(), 2);
        assert_eq!(mixnums.params[0].kind, MixinParamKind::ByValue);
        assert!(
            mixnums.params[0].ty.is_some(),
            "a declared-type param keeps its type"
        );

        // --- the body is an owned clone (block-yield form preserved).
        assert!(
            matches!(only("MixNums").body, MethodBody::Block(_)),
            "MixNums keeps its block body"
        );
    }

    /// MX-T2: collecting against the REAL `Mixins.bf` verify-corpus fixture pins
    /// that the actual shapes the design enumerates are captured with the right
    /// flags. `GetVal2(out int a)` records an `Out` param; the `out` form is a
    /// gated kind for MX-T3. (Reads the corpus file relative to the crate.)
    #[test]
    fn mx_t2_collects_real_mixins_bf_fixture() {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../beef-tests/feature-suite/src/Mixins.bf");
        let src = std::fs::read_to_string(&path).expect("Mixins.bf fixture exists");
        let unit = parse_file(&src, FileId(0)).0;
        let files = [SourceFile {
            file: FileId(0),
            src: &src,
            unit: &unit,
            name: "",
        }];
        let t = StructTable::build(&files);

        // The header static mixin: a non-generic, non-place, value-yield mixin.
        let mixnums = &t.mixins.get("MixNums").expect("MixNums collected")[0];
        assert_eq!(mixnums.src_file, 0);
        assert!(!mixnums.has_lambda_or_localfn);
        assert!(!mixnums.yields_place);
        assert!(mixnums.generic_params.is_empty());

        // `GetRef` yields `ref a` — the lvalue-yield gated shape.
        assert!(
            t.mixins.get("GetRef").expect("GetRef collected")[0].yields_place,
            "GetRef yields a place"
        );

        // `MixB` carries a local `void AddIt()` — the lambda/local-fn gate.
        assert!(
            t.mixins.get("MixB").expect("MixB collected")[0].has_lambda_or_localfn,
            "MixB has a local function"
        );

        // `CircularMixin` is generic — and OVERLOADED (`<T>` and `<K,V>`); both
        // are collected with non-empty generic params.
        let circ = t.mixins.get("CircularMixin").expect("CircularMixin collected");
        assert_eq!(circ.len(), 2, "two CircularMixin overloads");
        assert!(circ.iter().all(|d| !d.generic_params.is_empty()));

        // `GetVal2(out int a)` records an `Out` param kind (gated in MX-T3).
        let getval2 = &t.mixins.get("GetVal2").expect("GetVal2 collected")[0];
        assert_eq!(getval2.params.len(), 1);
        assert_eq!(getval2.params[0].kind, MixinParamKind::Out);

        // The LOCAL mixin inside `TestLocalMixin` is collected, owner-less.
        let aan = &t
            .mixins
            .get("AppendAndNullify")
            .expect("local mixin AppendAndNullify collected")[0];
        assert_eq!(aan.owner, None, "a local mixin has no owner");
    }

    /// MX-T2.5: the strict-expansion-gate predicate (`mixin_expandable`)
    /// classifies each representative `Mixins.bf` shape per mixins.md §3.8. Drives
    /// off the MX-T2 registry (`StructTable.mixins`) built from the REAL fixture,
    /// plus a synthetic "model EXPAND case" to prove the predicate accepts a
    /// supported shape. This is the contract MX-T3 enforces (R7): every fixture
    /// shape DECLINES → expansion fires nowhere on `Mixins.bf` → verify-clean.
    #[test]
    fn mx_t2_5_gate_predicate_classifies_mixins_bf_shapes() {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../beef-tests/feature-suite/src/Mixins.bf");
        let src = std::fs::read_to_string(&path).expect("Mixins.bf fixture exists");
        let unit = parse_file(&src, FileId(0)).0;
        let files = [SourceFile {
            file: FileId(0),
            src: &src,
            unit: &unit,
            name: "",
        }];
        let t = StructTable::build(&files);

        // Helper: the first overload of a known mixin name.
        let first = |name: &str| -> &MixinDef {
            &t.mixins
                .get(name)
                .unwrap_or_else(|| panic!("`{name}` collected"))[0]
        };

        // A neutral call site: same-file (src_file 0), instance context
        // (has_this true so the static-`this` guard never fires spuriously),
        // arity matched per-mixin, no type args, not const/comptime, not a
        // cascade. Each shape's DECLINE comes from the def/param/body, not this.
        let site = |arity: usize| MixinCallSite {
            has_type_args: false,
            arg_count: arity,
            has_this: true,
            caller_src_file: 0,
            in_const_or_comptime: false,
            cascade: false,
        };
        let body_src = |d: &MixinDef| t.srcs[d.src_file].as_str();
        let classify = |name: &str, arity: usize| -> Result<(), MixinDecline> {
            let d = first(name);
            mixin_expandable(d, &site(arity), body_src(d))
        };

        // --- Generic mixins → DECLINE(Generic). (§3.8)
        for g in ["CircularMixin", "DisposeIt", "Test", "Test2", "Pop", "ExtendSpan"] {
            assert_eq!(
                classify(g, 1),
                Err(MixinDecline::Generic),
                "{g} is generic → DECLINE(Generic)"
            );
        }

        // --- A generic CALL (`Name!<T>(…)`) on a non-generic-arity site still
        //     declines via the call's own `type_args` flag.
        {
            let d = first("Test"); // Test(Type value) non-generic overload exists,
            // but [0] is the `<T>` one; the call-side flag declines regardless.
            let mut s = site(1);
            s.has_type_args = true;
            assert_eq!(mixin_expandable(d, &s, body_src(d)), Err(MixinDecline::Generic));
        }

        // --- Lambda / local-fn body → DECLINE(LambdaOrLocalFn). MixB has an
        //     inner `void AddIt()`. (§3.8/§6)
        assert_eq!(
            classify("MixB", 1),
            Err(MixinDecline::LambdaOrLocalFn),
            "MixB's local fn → DECLINE(LambdaOrLocalFn)"
        );

        // --- Lvalue-yield body → DECLINE(YieldsPlace). GetRef yields `ref a`.
        //     (GetRef is a `var a` param AND yields a place; the place gate is
        //     listed before the var-write-back gate, but it ALSO writes back —
        //     either way DECLINE; assert the documented reason order.) (§3.8)
        assert!(
            matches!(
                classify("GetRef", 1),
                Err(MixinDecline::YieldsPlace | MixinDecline::VarWriteBackBody)
            ),
            "GetRef yields a place / writes back → DECLINE"
        );

        // --- `out` param → DECLINE(UnsupportedParamKind). GetVal2(out int a).
        assert_eq!(
            classify("GetVal2", 1),
            Err(MixinDecline::UnsupportedParamKind),
            "GetVal2's out param → DECLINE(UnsupportedParamKind)"
        );

        // --- param write-back body → DECLINE(VarWriteBackBody). GetVal
        //     (`a = 123`, param `a`), AppendAndNullify (`str = null`, param `str`).
        //     (§3.8)
        for w in ["GetVal", "AppendAndNullify"] {
            assert_eq!(
                classify(w, 1),
                Err(MixinDecline::VarWriteBackBody),
                "{w} assigns its param → DECLINE(VarWriteBackBody)"
            );
        }

        // --- MixA (`mA += addTo`) assigns the OWNER FIELD `mA` (a bare free name,
        //     not the param `addTo`) → DECLINE(FreeNameInBody). (§3.8)
        assert_eq!(
            classify("MixA", 1),
            Err(MixinDecline::FreeNameInBody),
            "MixA's bare `mA` is a free name → DECLINE(FreeNameInBody)"
        );

        // --- MixC: `static mixin MixC(var val) { val + sA }` — no write-back, no
        //     place-yield, but `sA` is a bare owner-static FREE NAME → DECLINE.
        assert_eq!(
            classify("MixC", 1),
            Err(MixinDecline::FreeNameInBody),
            "MixC's bare `sA` is a free name → DECLINE(FreeNameInBody)"
        );

        // --- Unwrap: `static mixin Unwrap(var res) { res.Value }` — the body is a
        //     simple member-yield on the param (no write-back, no free name: the
        //     base `res` IS the param, `.Value` is a member). The predicate alone
        //     would ACCEPT it; the DECLINE for `Unwrap!(svRes)..Trim()` comes from
        //     the CALL-SITE `cascade` flag (the `..`-cascade is an unsupported
        //     expression context). Assert BOTH: bare → Ok, cascade → DECLINE.
        assert_eq!(
            classify("Unwrap", 1),
            Ok(()),
            "Unwrap's body alone is a simple member-yield → predicate accepts"
        );
        {
            let d = first("Unwrap");
            let mut s = site(1);
            s.cascade = true;
            assert_eq!(
                mixin_expandable(d, &s, body_src(d)),
                Err(MixinDecline::CascadeTarget),
                "`Unwrap!(x)..Trim()` cascade target → DECLINE(CascadeTarget)"
            );
        }

        // --- Const/comptime context → DECLINE(ConstOrComptimeContext). The
        //     `const int cVal = MixNums!(3,5)` site. MixNums itself is the model
        //     EXPAND shape, so the DECLINE here is purely the context flag.
        {
            let d = first("MixNums");
            let mut s = site(2);
            s.in_const_or_comptime = true;
            assert_eq!(
                mixin_expandable(d, &s, body_src(d)),
                Err(MixinDecline::ConstOrComptimeContext),
                "const-init context → DECLINE(ConstOrComptimeContext)"
            );
        }

        // --- Cross-file → DECLINE(CrossFile). MixNums declared in src_file 0;
        //     a caller in a different file declines (v1 same-file only).
        {
            let d = first("MixNums");
            let mut s = site(2);
            s.caller_src_file = 1;
            assert_eq!(
                mixin_expandable(d, &s, body_src(d)),
                Err(MixinDecline::CrossFile),
                "cross-file call → DECLINE(CrossFile)"
            );
        }

        // --- MixNums is the MODEL shape: non-generic, no lambda, no place-yield,
        //     ByValue params, no write-back, no free name (refs only `a`,`b`). At
        //     a plain same-file statement/expression site it is EXPANDABLE — this
        //     proves the predicate ACCEPTS a supported shape (not vacuously all-
        //     decline). (NOTE: the const-init site above still declines; the bare
        //     `MixNums!(…)` model case is what MX-T3's run-corpus exercises.)
        assert_eq!(
            classify("MixNums", 2),
            Ok(()),
            "MixNums at a plain same-file site is the model EXPAND case"
        );

        // --- A synthetic minimal expression mixin proves the EXPAND path is real
        //     and self-contained (the model MX-T3 run-corpus shape `Double!(x)`).
        let dsrc = "class C { static mixin Double(int x) { x * 2 } }";
        let dunit = parse_file(dsrc, FileId(0)).0;
        let dfiles = [SourceFile {
            file: FileId(0),
            src: dsrc,
            unit: &dunit,
            name: "",
        }];
        let dt = StructTable::build(&dfiles);
        let dbl = &dt.mixins.get("Double").expect("Double collected")[0];
        assert_eq!(
            mixin_expandable(dbl, &site(1), dt.srcs[dbl.src_file].as_str()),
            Ok(()),
            "a simple `Double(int x) => x*2` mixin is expandable"
        );

        // --- Arity mismatch is defensively declined (MX-T3's resolver matches by
        //     arity first, but the predicate re-checks).
        assert_eq!(
            mixin_expandable(dbl, &site(2), dt.srcs[dbl.src_file].as_str()),
            Err(MixinDecline::UnsupportedParamKind),
            "arity mismatch → DECLINE"
        );
    }

    /// RF-T3: `reflect_policy` maps attribute flags to bits, and `lower_program`
    /// records a correct `TypeMeta` per reflectable class with dense, name-sorted
    /// type-ids.
    ///
    /// A `[Reflect(.Fields)]`-marked class gets the `FIELDS` policy and its
    /// user-declared fields recorded (the synthetic `$header` is excluded); an
    /// un-annotated class gets the module default (`TYPE`) and — because fields
    /// are policy-gated — an EMPTY field list even though it has the same shape.
    /// This is the differential the strip tests pin (RF-T4): marked emits its
    /// fields, unmarked does not. The two classes' type-ids are dense (0..N) and
    /// assigned in name-sorted order, so they are stable across corlib growth.
    #[test]
    fn rf_t3_records_policy_gated_type_meta_with_dense_name_sorted_ids() {
        // First: the pure-policy function maps the captured RF-T0 attr args to
        // bits exactly (no module / lowering needed).
        let none = ReflectPolicy::NONE;
        let dflt = ReflectPolicy::TYPE;
        // `[Reflect(.Fields)]` → TYPE | FIELDS.
        let dotident = |name_text: &str, full: &str| -> ReflectPolicy {
            // Build a one-arg `[Reflect(.X)]` attribute over a tiny source so the
            // `Expr::DotIdent { name }` span resolves to `name_text`.
            let unit = parse_file(full, FileId(0)).0;
            let td = unit
                .items
                .iter()
                .find_map(|it| match it {
                    Item::Type(td) => Some(td),
                    _ => None,
                })
                .expect("a type decl");
            let _ = name_text;
            reflect_policy(&td.attributes, full, none)
        };
        let p_fields = dotident("Fields", "[Reflect(.Fields)] class C { public int32 x; }");
        assert!(p_fields.has(ReflectPolicy::TYPE), "TYPE minimum is set");
        assert!(p_fields.has(ReflectPolicy::FIELDS), ".Fields sets FIELDS");
        assert!(!p_fields.has(ReflectPolicy::METHODS), ".Fields must NOT set METHODS");
        let p_methods = dotident("Methods", "[Reflect(.Methods)] class C { }");
        assert!(p_methods.has(ReflectPolicy::METHODS), ".Methods sets METHODS");
        assert!(!p_methods.has(ReflectPolicy::FIELDS), ".Methods must NOT set FIELDS");
        let p_all = dotident("All", "[Reflect(.All)] class C { }");
        assert_eq!(p_all, ReflectPolicy::ALL, ".All ⇒ ALL");
        let p_bare = dotident("", "[Reflect] class C { }");
        assert!(
            p_bare.has(ReflectPolicy::FIELDS) && p_bare.has(ReflectPolicy::METHODS),
            "bare [Reflect] ⇒ TYPE|FIELDS|METHODS"
        );
        let p_always = dotident("", "[AlwaysInclude] class C { }");
        assert_eq!(p_always, ReflectPolicy::ALL, "[AlwaysInclude] ⇒ ALL");
        // No reflection attribute ⇒ the module default.
        let unit = parse_file("class Plain { }", FileId(0)).0;
        let td = unit.items.iter().find_map(|it| match it {
            Item::Type(td) => Some(td),
            _ => None,
        });
        assert_eq!(
            reflect_policy(&td.unwrap().attributes, "class Plain { }", dflt),
            dflt,
            "no [Reflect] ⇒ module default (TYPE)"
        );

        // Now the end-to-end recording: build a module with a marked + unmarked
        // class and inspect `module.type_meta`.
        let src = r#"
            [Reflect(.Fields)]
            class Marked { public int32 mX; public int32 mY; }
            class Unmarked { public int32 mX; public int32 mY; }
            class Program { public static int32 Main() { return 0; } }
        "#;
        let (unit, pd) = parse_file(src, FileId(0));
        assert!(pd.is_empty(), "parse diagnostics: {pd:?}");
        let files = [SourceFile {
            file: FileId(0),
            src,
            unit: &unit,
            name: "",
        }];
        let program = crate::analyze(&files);
        let module = lower_program(&files, &program);

        let find = |name: &str| -> &TypeMeta {
            module
                .type_meta
                .iter()
                .find(|t| t.name == name)
                .unwrap_or_else(|| panic!("type_meta entry for {name} (have: {:?})",
                    module.type_meta.iter().map(|t| &t.name).collect::<Vec<_>>()))
        };

        let marked = find("Marked");
        assert!(marked.is_ref, "Marked is a class (Ref)");
        assert!(
            marked.policy.has(ReflectPolicy::FIELDS),
            "Marked has FIELDS policy"
        );
        assert_eq!(
            marked.fields.len(),
            2,
            "Marked records its 2 user fields ($header excluded)"
        );
        assert_eq!(marked.fields[0].name, "mX");
        assert_eq!(marked.fields[1].name, "mY");
        // The `$header` is excluded but field_index is the PHYSICAL body index
        // (offset-0 $header pushes user fields to index 1, 2).
        assert_eq!(marked.fields[0].field_index, 1);
        assert_eq!(marked.fields[1].field_index, 2);

        let unmarked = find("Unmarked");
        assert!(unmarked.is_ref, "Unmarked is a class (Ref)");
        assert_eq!(
            unmarked.policy,
            ReflectPolicy::TYPE,
            "Unmarked gets the default (TYPE) policy"
        );
        assert!(
            unmarked.fields.is_empty(),
            "Unmarked's fields are policy-gated empty (the strip differential)"
        );

        // Dense + name-sorted ids: every type-id is in 0..N (dense), the
        // VtableDef.type_id matches the TypeMeta.type_id for the same class, and
        // a name-sort means a class that sorts earlier has a strictly smaller id.
        let n = module.type_meta.len() as u32;
        let mut ids: Vec<u32> = module.type_meta.iter().map(|t| t.type_id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(
            ids.len() as u32,
            n,
            "type-ids are unique (one per reflectable type)"
        );
        assert_eq!(*ids.first().unwrap(), 0, "dense ids start at 0");
        assert_eq!(*ids.last().unwrap(), n - 1, "dense ids are contiguous 0..N");

        // VtableDef.type_id == the matching TypeMeta.type_id (same dense id feeds
        // both the ClassVData mType word and the metadata).
        for tm in &module.type_meta {
            let want = classvdata_name(&format!("{}.", tm.name));
            // The simple-name prefix may be namespaced for corlib types; match by
            // the user classes whose prefix is exactly "<name>.".
            if let Some(vt) = module.vtables.iter().find(|v| v.name == want) {
                assert_eq!(
                    vt.type_id, tm.type_id,
                    "VtableDef.type_id must equal TypeMeta.type_id for {}",
                    tm.name
                );
            }
        }

        // Name-sort stability: among the user classes, the dense ids honor the
        // mangled-name (prefix) order. "Marked" < "Program" < "Unmarked"
        // lexicographically among user types, but corlib types interleave by
        // name, so assert the RELATIVE order holds (Marked before Unmarked).
        assert!(
            marked.type_id < unmarked.type_id,
            "name-sort: Marked ({}) must get a smaller id than Unmarked ({})",
            marked.type_id,
            unmarked.type_id
        );
    }

    /// CA-T3: `assign_type_ids_and_meta` resolves each reflectable type's RAW
    /// `type_attr_data` (CA-T1: simple-name + folded args) into `TypeMeta.attributes`
    /// — built-in markers (`Reflect`) skipped, user CLASS attrs resolved to their
    /// dense `attr_type_id`, ctor args carried through, and the whole thing gated by
    /// the FIELDS policy (unmarked ⇒ empty). Behavior-preserving: populated, not yet
    /// emitted (CA-T4 lowers the `%struct.AttributeInfo` table).
    #[test]
    fn custom_attributes_resolve_into_type_meta() {
        let src = r#"
            class MyAttr { }
            class Priority { public this(int32 p) { } }
            [Reflect, MyAttr, Priority(42)]
            class C { public int32 mX; }
                     [MyAttr]
            class Unmarked { public int32 mX; }
            class Program { public static int32 Main() { return 0; } }
        "#;
        let (unit, pd) = parse_file(src, FileId(0));
        assert!(pd.is_empty(), "parse diagnostics: {pd:?}");
        let files = [SourceFile {
            file: FileId(0),
            src,
            unit: &unit,
            name: "",
        }];
        let program = crate::analyze(&files);
        let module = lower_program(&files, &program);

        let find = |name: &str| -> &TypeMeta {
            module
                .type_meta
                .iter()
                .find(|t| t.name == name)
                .unwrap_or_else(|| {
                    panic!(
                        "type_meta entry for {name} (have: {:?})",
                        module.type_meta.iter().map(|t| &t.name).collect::<Vec<_>>()
                    )
                })
        };

        // The dense ids of the two user attribute CLASSES — both are
        // `StructKind::Ref`, so both are in `type_id_of`.
        let my_attr_id = find("MyAttr").type_id;
        let priority_id = find("Priority").type_id;

        // The marked type `C` records its attributes: `Reflect` SKIPPED (built-in
        // marker, no backing class), `MyAttr` resolved to its dense id (no args),
        // `Priority(42)` resolved with the folded `Int(42, I64)` ctor arg carried
        // through — IN SOURCE ORDER.
        let c = find("C");
        assert!(
            c.policy.has(ReflectPolicy::FIELDS),
            "C is [Reflect]-marked (FIELDS policy gates attributes in)"
        );
        assert_eq!(
            c.attributes,
            vec![
                AttrMeta {
                    attr_type_id: my_attr_id,
                    args: vec![],
                },
                AttrMeta {
                    attr_type_id: priority_id,
                    args: vec![Const::Int(42, IrType::I64)],
                },
            ],
            "C: Reflect skipped; MyAttr + Priority(42) resolved with args carried"
        );

        // An UNMARKED class (no FIELDS policy) strips its attributes — the same
        // gating as fields/methods.
        let unmarked = find("Unmarked");
        assert_eq!(
            unmarked.policy,
            ReflectPolicy::TYPE,
            "Unmarked gets the default (TYPE) policy — no FIELDS bit"
        );
        assert!(
            unmarked.attributes.is_empty(),
            "Unmarked's attributes are policy-gated empty (the strip differential)"
        );

        // The attribute classes themselves carry no attributes (they are unmarked,
        // and they have none anyway).
        assert!(find("MyAttr").attributes.is_empty());
        assert!(find("Priority").attributes.is_empty());
    }

    /// RF-T4 / CA-T2: the corlib `Type` value-`struct`'s lowered layout MUST be
    /// ABI-identical to the `%struct.Type` aggregate `emit_metadata` writes:
    ///   { i32, i32, i32, i32, i32, ptr, ptr, ptr, i32, ptr }
    ///   = { mSize, mTypeId, mFlags, mFieldCount, mMethodCount, mName, mFields,
    ///       mMethods, mAttrCount, mAttributes }
    /// CA-T2 APPENDED `mAttrCount`@8 + `mAttributes`@9 (custom attributes) — the
    /// existing field indices (mFieldCount@3, mFields@6, mMethods@7) are STABLE.
    /// As a `struct` (not a class) `Type` carries NO `$header`, so its field
    /// order starts at index 0 and matches the headerless emitted constant — the
    /// §4.5 off-by-one hazard is eliminated. If this drifts, `typeof(T).Field`
    /// reads the wrong offset (the verify-clean-but-wrong slot-shift detector).
    #[test]
    fn corlib_type_layout_matches_struct_type_aggregate() {
        let src = "class Program { public static int32 Main() { return 0; } }";
        let (unit, pd) = parse_file(src, FileId(0));
        assert!(pd.is_empty(), "parse diagnostics: {pd:?}");
        let files = [SourceFile { file: FileId(0), src, unit: &unit, name: "" }];
        let program = crate::analyze(&files);
        let module = lower_program(&files, &program);

        // The corlib `Type` struct (registered by the prelude).
        let ty = module
            .structs
            .iter()
            .find(|s| s.name == "Type" || s.name.ends_with(".Type"))
            .unwrap_or_else(|| panic!(
                "corlib `Type` struct present (have: {:?})",
                module.structs.iter().map(|s| &s.name).collect::<Vec<_>>()
            ));

        // The exact field IR types `emit_metadata`'s `%struct.Type` uses, in
        // order. A value struct has NO `$header`, so field 0 is `mSize`.
        // CA-T2 appended mAttrCount@8 + mAttributes@9 (10 fields total).
        let expected: [IrType; 10] = [
            IrType::I32, // mSize
            IrType::I32, // mTypeId
            IrType::I32, // mFlags
            IrType::I32, // mFieldCount
            IrType::I32, // mMethodCount
            IrType::Ptr, // mName : char8*
            IrType::Ptr, // mFields : %FieldInfo*
            IrType::Ptr, // mMethods : %MethodInfo*
            IrType::I32, // mAttrCount
            IrType::Ptr, // mAttributes : %AttributeInfo*
        ];
        assert_eq!(
            ty.fields.len(),
            expected.len(),
            "corlib `Type` field count must match %struct.Type (no $header): got {:?}",
            ty.fields.iter().map(|f| (&f.name, f.ty)).collect::<Vec<_>>()
        );
        for (i, want) in expected.iter().enumerate() {
            assert_eq!(
                ty.fields[i].ty, *want,
                "corlib `Type` field {} ({}) IR type must match %struct.Type",
                i, ty.fields[i].name
            );
        }
        // The first field must NOT be a `$header` (the value-struct guarantee).
        assert_ne!(
            ty.fields[0].name, "$header",
            "corlib `Type` must be a value struct (no $header), else field indices shift"
        );
    }

    /// RF-T6: the corlib `FieldInfo` value-`struct`'s lowered layout MUST be
    /// ABI-identical to the `%struct.FieldInfo` aggregate `emit_metadata` writes:
    ///   { ptr, i32, i32 } = { mName(char8*), mOffset, mTypeId }
    /// As a `struct` (not a class) `FieldInfo` carries NO `$header`, so field 0
    /// is `mName` and the struct's ABI size (16 bytes) matches the array element
    /// the backend packs — so `Type.mFields[i]` (a `FieldInfo*` index) strides
    /// correctly over the emitted `[k x %FieldInfo]` array. If this drifts,
    /// `typeof(T).GetField(i)` reads the wrong entry.
    #[test]
    fn corlib_fieldinfo_layout_matches_struct_fieldinfo_aggregate() {
        let src = "class Program { public static int32 Main() { return 0; } }";
        let (unit, pd) = parse_file(src, FileId(0));
        assert!(pd.is_empty(), "parse diagnostics: {pd:?}");
        let files = [SourceFile { file: FileId(0), src, unit: &unit, name: "" }];
        let program = crate::analyze(&files);
        let module = lower_program(&files, &program);

        // The corlib `FieldInfo` struct (registered by the prelude).
        let fi = module
            .structs
            .iter()
            .find(|s| s.name == "FieldInfo" || s.name.ends_with(".FieldInfo"))
            .unwrap_or_else(|| panic!(
                "corlib `FieldInfo` struct present (have: {:?})",
                module.structs.iter().map(|s| &s.name).collect::<Vec<_>>()
            ));

        // The exact field IR types `emit_metadata`'s `%struct.FieldInfo` uses, in
        // order. A value struct has NO `$header`, so field 0 is `mName`.
        let expected: [IrType; 3] = [
            IrType::Ptr, // mName : char8*
            IrType::I32, // mOffset
            IrType::I32, // mTypeId
        ];
        assert_eq!(
            fi.fields.len(),
            expected.len(),
            "corlib `FieldInfo` field count must match %struct.FieldInfo (no $header): got {:?}",
            fi.fields.iter().map(|f| (&f.name, f.ty)).collect::<Vec<_>>()
        );
        for (i, want) in expected.iter().enumerate() {
            assert_eq!(
                fi.fields[i].ty, *want,
                "corlib `FieldInfo` field {} ({}) IR type must match %struct.FieldInfo",
                i, fi.fields[i].name
            );
        }
        // The first field must NOT be a `$header` (the value-struct guarantee).
        assert_ne!(
            fi.fields[0].name, "$header",
            "corlib `FieldInfo` must be a value struct (no $header), else field indices shift"
        );
    }

    /// RF-T7: the corlib `MethodInfo` value-`struct`'s lowered layout MUST be
    /// ABI-identical to the `%struct.MethodInfo` aggregate `emit_metadata` writes:
    ///   { ptr, ptr, i32 } = { mName(char8*), mSymbol(char8*), mParamCount }
    /// As a `struct` (not a class) `MethodInfo` carries NO `$header`, so field 0
    /// is `mName` and the struct's ABI size (24 bytes) matches the array element
    /// the backend packs — so `Type.mMethods[i]` (a `MethodInfo*` index) strides
    /// correctly over the emitted `[m x %MethodInfo]` array. If this drifts,
    /// `typeof(T).GetMethod(i)` reads the wrong entry. Symmetric with the RF-T6
    /// FieldInfo layout test.
    #[test]
    fn corlib_methodinfo_layout_matches_struct_methodinfo_aggregate() {
        let src = "class Program { public static int32 Main() { return 0; } }";
        let (unit, pd) = parse_file(src, FileId(0));
        assert!(pd.is_empty(), "parse diagnostics: {pd:?}");
        let files = [SourceFile { file: FileId(0), src, unit: &unit, name: "" }];
        let program = crate::analyze(&files);
        let module = lower_program(&files, &program);

        // The corlib `MethodInfo` struct (registered by the prelude).
        let mi = module
            .structs
            .iter()
            .find(|s| s.name == "MethodInfo" || s.name.ends_with(".MethodInfo"))
            .unwrap_or_else(|| panic!(
                "corlib `MethodInfo` struct present (have: {:?})",
                module.structs.iter().map(|s| &s.name).collect::<Vec<_>>()
            ));

        // The exact field IR types `emit_metadata`'s `%struct.MethodInfo` uses, in
        // order. A value struct has NO `$header`, so field 0 is `mName`.
        let expected: [IrType; 3] = [
            IrType::Ptr, // mName : char8*
            IrType::Ptr, // mSymbol : char8*
            IrType::I32, // mParamCount
        ];
        assert_eq!(
            mi.fields.len(),
            expected.len(),
            "corlib `MethodInfo` field count must match %struct.MethodInfo (no $header): got {:?}",
            mi.fields.iter().map(|f| (&f.name, f.ty)).collect::<Vec<_>>()
        );
        for (i, want) in expected.iter().enumerate() {
            assert_eq!(
                mi.fields[i].ty, *want,
                "corlib `MethodInfo` field {} ({}) IR type must match %struct.MethodInfo",
                i, mi.fields[i].name
            );
        }
        // The first field must NOT be a `$header` (the value-struct guarantee).
        assert_ne!(
            mi.fields[0].name, "$header",
            "corlib `MethodInfo` must be a value struct (no $header), else field indices shift"
        );
    }

    /// CA-T2: the corlib `AttributeInfo` value-`struct`'s lowered layout MUST be
    /// ABI-identical to the `%struct.AttributeInfo` aggregate `emit_metadata`
    /// writes:
    ///   { i32, i32, ptr } = { mAttrTypeId, mArgCount, mArgs(i64*) }
    /// As a `struct` (not a class) `AttributeInfo` carries NO `$header`, so field
    /// 0 is `mAttrTypeId` and the struct's ABI size (16 bytes: i32+i32=8 + ptr=8)
    /// matches the array element the backend packs (CA-T4) — so
    /// `Type.mAttributes[i]` (an `AttributeInfo*` index) strides correctly over
    /// the emitted `[k x %AttributeInfo]` array. If this drifts,
    /// `typeof(T).GetCustomAttribute(i)` reads the wrong entry — the AttributeInfo
    /// slot-shift detector (symmetric with the FieldInfo/MethodInfo layout pins).
    #[test]
    fn corlib_attributeinfo_layout_matches_struct_attributeinfo_aggregate() {
        let src = "class Program { public static int32 Main() { return 0; } }";
        let (unit, pd) = parse_file(src, FileId(0));
        assert!(pd.is_empty(), "parse diagnostics: {pd:?}");
        let files = [SourceFile { file: FileId(0), src, unit: &unit, name: "" }];
        let program = crate::analyze(&files);
        let module = lower_program(&files, &program);

        // The corlib `AttributeInfo` struct (registered by the prelude).
        let ai = module
            .structs
            .iter()
            .find(|s| s.name == "AttributeInfo" || s.name.ends_with(".AttributeInfo"))
            .unwrap_or_else(|| panic!(
                "corlib `AttributeInfo` struct present (have: {:?})",
                module.structs.iter().map(|s| &s.name).collect::<Vec<_>>()
            ));

        // The exact field IR types `emit_metadata`'s `%struct.AttributeInfo` uses,
        // in order. A value struct has NO `$header`, so field 0 is `mAttrTypeId`.
        let expected: [IrType; 3] = [
            IrType::I32, // mAttrTypeId
            IrType::I32, // mArgCount
            IrType::Ptr, // mArgs : int64*
        ];
        assert_eq!(
            ai.fields.len(),
            expected.len(),
            "corlib `AttributeInfo` field count must match %struct.AttributeInfo (no $header): got {:?}",
            ai.fields.iter().map(|f| (&f.name, f.ty)).collect::<Vec<_>>()
        );
        for (i, want) in expected.iter().enumerate() {
            assert_eq!(
                ai.fields[i].ty, *want,
                "corlib `AttributeInfo` field {} ({}) IR type must match %struct.AttributeInfo",
                i, ai.fields[i].name
            );
        }
        // The first field must NOT be a `$header` (the value-struct guarantee).
        assert_ne!(
            ai.fields[0].name, "$header",
            "corlib `AttributeInfo` must be a value struct (no $header), else field indices shift"
        );
    }

    /// CB-T3: a `[Comptime, EmitGenerator]` method must (a) record an `EmitJob`
    /// keyed by its owner's qualified name + its mangled symbol, (b) STILL appear
    /// in `module.comptime` (the generator is also a comptime fn — the strip/fold
    /// sweep drops it), and (c) have its `Compiler.EmitTypeBody("...")` call
    /// REWRITTEN in the lowered body to `call __newbf_ct_emit(i32, ptr, i32)`,
    /// with NO `Compiler.EmitTypeBody` method call left behind.
    #[test]
    fn cb_t3_emit_generator_records_job_and_rewrites_body() {
        let emit_text = "public int SumXY() { return this.x + this.y; }";
        let src = format!(
            r#"
            class Vec2 {{
                public int x;
                public int y;

                [Comptime, EmitGenerator]
                public static void Generate() {{
                    Compiler.EmitTypeBody("{emit_text}");
                }}
            }}
        "#
        );
        let (unit, pd) = parse_file(&src, FileId(0));
        assert!(pd.is_empty(), "parse diagnostics: {pd:?}");
        let files = [SourceFile { file: FileId(0), src: &src, unit: &unit, name: "" }];
        let program = crate::analyze(&files);
        let module = lower_program(&files, &program);

        // (a) exactly one EmitJob, with the right owner qual-name + symbol.
        assert_eq!(
            module.emit_jobs.len(),
            1,
            "expected one EmitJob, got {:?}",
            module.emit_jobs
        );
        let job = &module.emit_jobs[0];
        assert_eq!(job.owner_qual_name, "Vec2", "owner qual-name routes emission");
        assert_eq!(
            job.symbol, "Vec2.Generate",
            "EmitJob.symbol is the generator's mangled symbol (CB-T4 JIT-runs it)"
        );

        // (b) the generator is STILL a recorded comptime fn (dropped by the
        // fold/strip sweep that reads `module.comptime`).
        assert!(
            module.comptime.iter().any(|c| c == "Vec2.Generate"),
            "the generator must still be in module.comptime, have: {:?}",
            module.comptime
        );

        // (c) the lowered generator body calls `__newbf_ct_emit(i32, ptr, i32)`
        // and contains NO residual `Compiler.EmitTypeBody` call.
        let gen_fn = module
            .funcs
            .iter()
            .find(|f| f.name == "Vec2.Generate")
            .expect("the generator function is lowered");

        let mut saw_ct_emit = false;
        for inst in &gen_fn.insts {
            if let InstKind::Call { callee, args } = &inst.kind {
                assert!(
                    !callee.name.contains("EmitTypeBody"),
                    "no `Compiler.EmitTypeBody` call may remain after the rewrite (saw `{}`)",
                    callee.name
                );
                if callee.name == "__newbf_ct_emit" {
                    saw_ct_emit = true;
                    // void __newbf_ct_emit(i32 owner, char8* ptr, i32 len)
                    assert_eq!(inst.ty, IrType::Void, "the shim returns void");
                    assert_eq!(args.len(), 3, "shim takes (owner_id, ptr, len)");
                    // arg0: the owner id as an i32 literal (Vec2's StructId).
                    assert!(
                        matches!(args[0], Value::Const(Const::Int(_, IrType::I32))),
                        "arg0 must be an i32 owner-id literal, got {:?}",
                        args[0]
                    );
                    // arg1: the emitted text as a `char8*` string constant.
                    assert!(
                        matches!(&args[1], Value::Const(Const::Str(s)) if s == emit_text),
                        "arg1 must be the emitted text as a Str constant, got {:?}",
                        args[1]
                    );
                    // arg2: the byte length as an i32 literal.
                    assert!(
                        matches!(
                            args[2],
                            Value::Const(Const::Int(n, IrType::I32)) if n == emit_text.len() as i128
                        ),
                        "arg2 must be the i32 byte length, got {:?}",
                        args[2]
                    );
                }
            }
        }
        assert!(
            saw_ct_emit,
            "the generator body must contain a `call __newbf_ct_emit(i32, ptr, i32)` (the rewrite)"
        );

        // The shim extern is declared with the exact C ABI emit.rs expects.
        let shim = module
            .funcs
            .iter()
            .find(|f| f.name == "__newbf_ct_emit")
            .expect("__newbf_ct_emit extern declared on the module");
        assert!(shim.is_extern, "__newbf_ct_emit is a body-less extern");
        assert_eq!(shim.ret, IrType::Void);
        assert_eq!(
            shim.params.iter().map(|p| p.ty).collect::<Vec<_>>(),
            vec![IrType::I32, IrType::Ptr, IrType::I32],
            "shim signature must be void(i32, ptr, i32)"
        );
    }

    /// CB-T3 behavior-preservation: a plain `[Comptime]` method (NO
    /// `[EmitGenerator]`) is NOT an emission generator — `emit_jobs` stays empty,
    /// and a `Compiler.EmitTypeBody(...)` call inside an *ordinary* (non-emit)
    /// method is NOT rewritten (it stays an ordinary method call). This pins that
    /// the corpus (which uses `[Comptime]` + `Compiler.EmitTypeBody` heavily but
    /// never `[EmitGenerator]`) is untouched.
    #[test]
    fn cb_t3_plain_comptime_is_not_an_emit_generator() {
        let src = r#"
            class Vec2 {
                [Comptime]
                public static void NotAGenerator() {
                    Compiler.EmitTypeBody("public int Z() { return 0; }");
                }
            }
        "#;
        let (unit, pd) = parse_file(src, FileId(0));
        assert!(pd.is_empty(), "parse diagnostics: {pd:?}");
        let files = [SourceFile { file: FileId(0), src, unit: &unit, name: "" }];
        let program = crate::analyze(&files);
        let module = lower_program(&files, &program);

        assert!(
            module.emit_jobs.is_empty(),
            "a plain [Comptime] method must NOT record an EmitJob, have: {:?}",
            module.emit_jobs
        );
        // It is still a comptime fn.
        assert!(module.comptime.iter().any(|c| c == "Vec2.NotAGenerator"));
        // And no `__newbf_ct_emit` shim was synthesized.
        assert!(
            !module.funcs.iter().any(|f| f.name == "__newbf_ct_emit"),
            "no emit shim should be declared without an [EmitGenerator]"
        );
    }

    /// Locate the lowered generator function `Owner.Generate` in a module built
    /// from `src` (parse → analyze → lower). Shared by the CR-T0 tests.
    #[cfg(test)]
    fn lower_generator_fn<'m>(
        module: &'m newbf_ir::Module,
        gen_name: &str,
    ) -> &'m newbf_ir::Function {
        module
            .funcs
            .iter()
            .find(|f| f.name == gen_name)
            .unwrap_or_else(|| panic!("the generator function `{gen_name}` is lowered"))
    }

    /// CR-T0: a `[Comptime, EmitGenerator]` generator whose
    /// `Compiler.EmitTypeBody(...)` argument is a **runtime `String`** (NOT a
    /// string literal) lowers to `call __newbf_ct_emit(i32, ptr, i32)` — the
    /// runtime path fired — with NO residual `Compiler.EmitTypeBody` call and NO
    /// diagnostic marker. The shim is fed `Ptr()`/`Length()` reads (via the
    /// methods table) on the lowered `String` value, length narrowed to i32.
    #[test]
    fn cr_t0_runtime_string_arg_rewrites_to_ct_emit() {
        let src = r#"
            class Vec2 {
                public int x;

                [Comptime, EmitGenerator]
                public static void Generate() {
                    String s = new String("public int Z() { return 0; }");
                    Compiler.EmitTypeBody(s);
                    delete s;
                }
            }
        "#;
        let (unit, pd) = parse_file(src, FileId(0));
        assert!(pd.is_empty(), "parse diagnostics: {pd:?}");
        let files = [SourceFile { file: FileId(0), src, unit: &unit, name: "" }];
        let program = crate::analyze(&files);
        let module = lower_program(&files, &program);

        let gen_fn = lower_generator_fn(&module, "Vec2.Generate");

        let mut saw_ct_emit = false;
        for inst in &gen_fn.insts {
            if let InstKind::Call { callee, args } = &inst.kind {
                // The runtime path must NOT leave an `EmitTypeBody` call behind…
                assert!(
                    !callee.name.contains("EmitTypeBody"),
                    "no `Compiler.EmitTypeBody` call may remain after the runtime rewrite (saw `{}`)",
                    callee.name
                );
                // …and must NOT emit the diagnostic marker (a `String` is valid).
                assert_ne!(
                    callee.name, "__newbf_ct_emit_error",
                    "a runtime String is a VALID arg — no diagnostic marker may be emitted"
                );
                if callee.name == "__newbf_ct_emit" {
                    saw_ct_emit = true;
                    // void __newbf_ct_emit(i32 owner, char8* ptr, i32 len)
                    assert_eq!(inst.ty, IrType::Void, "the shim returns void");
                    assert_eq!(args.len(), 3, "shim takes (owner_id, ptr, len)");
                    // arg0: the owner id as an i32 literal (Vec2's StructId).
                    assert!(
                        matches!(args[0], Value::Const(Const::Int(_, IrType::I32))),
                        "arg0 must be an i32 owner-id literal, got {:?}",
                        args[0]
                    );
                    // arg1: a RUNTIME pointer value (the `Ptr()` call result), NOT
                    // a static `Const::Str` like the literal path emits — this is
                    // the proof the runtime path (not the literal fast-path) ran.
                    assert!(
                        !matches!(&args[1], Value::Const(Const::Str(_))),
                        "arg1 must be a runtime Ptr() result on the runtime path, \
                         not a static string constant, got {:?}",
                        args[1]
                    );
                    // arg2: the length as an i32 — a runtime `coerce`d value, not a
                    // compile-time `Const::Int` length (the literal path's shape).
                    assert!(
                        !matches!(args[2], Value::Const(Const::Int(_, _))),
                        "arg2 must be a runtime (coerced) i32 length on the runtime \
                         path, not a const length, got {:?}",
                        args[2]
                    );
                }
            }
        }
        assert!(
            saw_ct_emit,
            "the runtime-String generator body must contain a `call __newbf_ct_emit(i32, ptr, i32)`"
        );

        // The runtime path reads the String's bytes/length via the methods table
        // (NOT field_addr): a `String.Ptr` and a `String.Length` call must be
        // present, feeding the shim.
        let calls: Vec<&str> = gen_fn
            .insts
            .iter()
            .filter_map(|i| match &i.kind {
                InstKind::Call { callee, .. } => Some(callee.name.as_str()),
                _ => None,
            })
            .collect();
        assert!(
            calls.iter().any(|c| c.ends_with(".Ptr") || c.ends_with("String.Ptr")),
            "the runtime path must read the buffer via a `String.Ptr` method call, calls: {calls:?}"
        );
        assert!(
            calls.iter().any(|c| c.ends_with(".Length") || c.ends_with("String.Length")),
            "the runtime path must read the length via a `String.Length` method call, calls: {calls:?}"
        );
    }

    /// CR-T0 / R4 (single-evaluation): a **side-effecting** `String`-builder
    /// argument to `Compiler.EmitTypeBody` is lowered EXACTLY ONCE. We feed
    /// `new String("...")` — whose allocation is a single, identifiable site — and
    /// assert the generator body allocates the String exactly once (no duplicate
    /// `newbf_alloc`/`new` from a double-lower). A double-lower would re-emit the
    /// allocation in the fall-through path, leaking one copy.
    #[test]
    fn cr_t0_runtime_string_arg_is_evaluated_once() {
        let src = r#"
            class Vec2 {
                public int x;

                [Comptime, EmitGenerator]
                public static void Generate() {
                    Compiler.EmitTypeBody(new String("public int Z() { return 0; }"));
                }
            }
        "#;
        let (unit, pd) = parse_file(src, FileId(0));
        assert!(pd.is_empty(), "parse diagnostics: {pd:?}");
        let files = [SourceFile { file: FileId(0), src, unit: &unit, name: "" }];
        let program = crate::analyze(&files);
        let module = lower_program(&files, &program);

        let gen_fn = lower_generator_fn(&module, "Vec2.Generate");

        // The String object body is allocated through `newbf_alloc` (MS ledger).
        // EXACTLY ONE allocation ⇒ the arg was lowered once (no double-eval).
        let alloc_calls = gen_fn
            .insts
            .iter()
            .filter(|i| {
                matches!(&i.kind, InstKind::Call { callee, .. } if callee.name == "newbf_alloc")
            })
            .count();
        assert_eq!(
            alloc_calls, 1,
            "the side-effecting `new String` arg must be evaluated EXACTLY ONCE \
             (a double-lower would emit two `newbf_alloc`s — one leaked); got {alloc_calls}"
        );

        // And exactly one shim call consumes it (not two).
        let ct_emit_calls = gen_fn
            .insts
            .iter()
            .filter(|i| {
                matches!(&i.kind, InstKind::Call { callee, .. } if callee.name == "__newbf_ct_emit")
            })
            .count();
        assert_eq!(
            ct_emit_calls, 1,
            "exactly one `__newbf_ct_emit` call must consume the single evaluation, got {ct_emit_calls}"
        );
        // No residual `EmitTypeBody`, no diagnostic marker (the arg is valid).
        for inst in &gen_fn.insts {
            if let InstKind::Call { callee, .. } = &inst.kind {
                assert!(!callee.name.contains("EmitTypeBody"));
                assert_ne!(callee.name, "__newbf_ct_emit_error");
            }
        }
    }

    /// CR-T0 / R4 (diagnostic-not-silent-decline): a `Compiler.EmitTypeBody`
    /// argument that is neither a string literal nor a `String` (here an `int32`)
    /// in a generator must produce a LOUD diagnostic — the `__newbf_ct_emit_error`
    /// marker — NOT a silent decline into the empty `EmitTypeBody(String)` stub,
    /// and NOT a panic. There must be NO residual `Compiler.EmitTypeBody` call and
    /// NO `__newbf_ct_emit` (the real shim) call (the bad arg never reaches it).
    #[test]
    fn cr_t0_non_string_arg_emits_diagnostic_marker() {
        let src = r#"
            class Vec2 {
                public int x;

                [Comptime, EmitGenerator]
                public static void Generate() {
                    int32 n = 7;
                    Compiler.EmitTypeBody(n);
                }
            }
        "#;
        let (unit, pd) = parse_file(src, FileId(0));
        assert!(pd.is_empty(), "parse diagnostics: {pd:?}");
        let files = [SourceFile { file: FileId(0), src, unit: &unit, name: "" }];
        let program = crate::analyze(&files);
        // Lowering a non-String, non-literal arg must NOT panic.
        let module = lower_program(&files, &program);

        let gen_fn = lower_generator_fn(&module, "Vec2.Generate");

        let mut saw_error_marker = false;
        for inst in &gen_fn.insts {
            if let InstKind::Call { callee, args } = &inst.kind {
                // The bad arg must NOT fall through to the `EmitTypeBody` stub…
                assert!(
                    !callee.name.contains("EmitTypeBody"),
                    "a bad arg must be diagnosed, NOT declined into the `EmitTypeBody` \
                     stub (saw `{}`)",
                    callee.name
                );
                // …and must NOT reach the real emit shim (no emission happens).
                assert_ne!(
                    callee.name, "__newbf_ct_emit",
                    "a non-String arg must NOT emit via the real shim"
                );
                if callee.name == "__newbf_ct_emit_error" {
                    saw_error_marker = true;
                    // void __newbf_ct_emit_error(i32 owner, char8* msg, i32 len)
                    assert_eq!(inst.ty, IrType::Void);
                    assert_eq!(args.len(), 3, "marker takes (owner_id, msg, len)");
                    assert!(
                        matches!(args[0], Value::Const(Const::Int(_, IrType::I32))),
                        "marker arg0 must be the i32 owner-id literal, got {:?}",
                        args[0]
                    );
                    // The message is a static string constant.
                    assert!(
                        matches!(&args[1], Value::Const(Const::Str(s)) if s.contains("EmitTypeBody")),
                        "marker arg1 must be the diagnostic text, got {:?}",
                        args[1]
                    );
                }
            }
        }
        assert!(
            saw_error_marker,
            "a non-String, non-literal `EmitTypeBody` arg must emit the loud \
             `__newbf_ct_emit_error` diagnostic marker (R4 — never a silent decline)"
        );

        // The marker extern is declared with the same C ABI as the emit shim.
        let marker = module
            .funcs
            .iter()
            .find(|f| f.name == "__newbf_ct_emit_error")
            .expect("__newbf_ct_emit_error extern declared on the module");
        assert!(marker.is_extern, "__newbf_ct_emit_error is a body-less extern");
        assert_eq!(marker.ret, IrType::Void);
        assert_eq!(
            marker.params.iter().map(|p| p.ty).collect::<Vec<_>>(),
            vec![IrType::I32, IrType::Ptr, IrType::I32],
            "marker signature must be void(i32, ptr, i32)"
        );
    }
}

/// N7: `e` without any wrapping parentheses.
fn strip_parens(e: &Expr) -> &Expr {
    match e {
        Expr::Paren { inner, .. } => strip_parens(inner),
        other => other,
    }
}

/// N8: a receiver that evaluating twice can't change — a name, `this`, or a
/// field chain of those.
fn is_place_like(e: &Expr) -> bool {
    match e {
        Expr::Ident(_) | Expr::This(_) => true,
        Expr::Paren { inner, .. } => is_place_like(inner),
        Expr::Member { base, .. } => is_place_like(base),
        _ => false,
    }
}

/// N8: the span of member name `name` written after receiver `base`
/// (`base.name`) — the first occurrence of it after the receiver's text.
fn field_name_span(base: &Expr, name: &str, src: &str) -> Span {
    let hi = base.span().hi as usize;
    let lo = src
        .get(hi..)
        .and_then(|rest| rest.find(name))
        .map_or(hi, |off| hi + off);
    let sp = base.span();
    Span { file: sp.file, lo: lo as u32, hi: (lo + name.len()) as u32 }
}
