//! A compilation module — a flat list of functions (definitions and
//! extern declarations). Aggregates/globals arrive with later sprints.
//!
//! The module is **environment-agnostic**: it carries no notion of "app"
//! vs. "comptime". Which world a module is lowered/JIT'd into is decided by
//! the lowering + JIT layer (the `world`-parameterized pipeline), not baked
//! into the IR — so the same IR serves both.

use crate::func::Function;
use crate::inst::Const;
use crate::ty::{IrType, StructId};

/// One field of a [`StructDef`]: its source name (for reports) and IR type.
#[derive(Clone, PartialEq, Debug)]
pub struct FieldDef {
    pub name: String,
    pub ty: IrType,
}

/// An aggregate type's layout: a name and its ordered fields. Concrete
/// offsets/sizes are derived by the backend from the field types (LLVM struct
/// layout); the IR keeps only the logical field order. Referenced from
/// [`IrType::Struct`](crate::IrType::Struct) by index into [`Module::structs`].
#[derive(Clone, PartialEq, Debug)]
pub struct StructDef {
    pub name: String,
    pub fields: Vec<FieldDef>,
}

/// A class ClassVData: a named global `%ClassVData = { i32 mType, [N x ptr] }`
/// holding the dense type-id word plus an ordered array of virtual-slot function
/// pointers. RF-T2: `new` stores its address into the object's `$header` (every
/// `StructKind::Ref` id gets one — entries empty ⇒ `[0 x ptr]`); a virtual /
/// interface call reaches the vtable via a struct-GEP into field 1
/// (`VtableBase`) then loads the slot and calls it indirectly. (Pre-RF-T2 this
/// was a bare `[N x ptr]` array; the `i32 mType` prefix shifted every slot, so
/// all dispatch routes through `VtableBase`.)
#[derive(Clone, PartialEq, Debug)]
pub struct VtableDef {
    /// Global symbol name (e.g. `"Dog.$cvdata"`), referenced by `GlobalAddr`.
    pub name: String,
    /// Slot → implementing function name, in slot order.
    pub entries: Vec<String>,
    /// The class's dense runtime **type-id** — the `i32 mType` word that leads
    /// the `ClassVData { i32 mType, [N x ptr] }` header (the reflection registry
    /// index). **RF-T1 only declares the field (default `0`); RF-T3 populates it
    /// (name-sorted dense ids), and RF-T2/RF-T5 read it** when reworking the
    /// header ABI / lowering `GetType`.
    pub type_id: u32,
}

/// The per-type reflection **strip policy** — a bitflags-like set deciding which
/// metadata tables a type emits. Computed by sema from `[Reflect(flags)]` /
/// `[AlwaysInclude]` + a module default (RF-T3); consumed by the backend
/// (RF-T4) to gate field/method table emission. `TYPE` (name+id+size) is the
/// always-on minimum.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct ReflectPolicy(pub u32);

impl ReflectPolicy {
    pub const NONE: ReflectPolicy = ReflectPolicy(0);
    pub const FIELDS: ReflectPolicy = ReflectPolicy(1);
    pub const METHODS: ReflectPolicy = ReflectPolicy(2);
    /// Always-on minimum (name + id + size).
    pub const TYPE: ReflectPolicy = ReflectPolicy(4);
    pub const ALL: ReflectPolicy = ReflectPolicy(7);

    /// `true` when `self` includes every bit of `b`.
    pub fn has(self, b: ReflectPolicy) -> bool {
        self.0 & b.0 == b.0
    }
}

/// One reflected field of a [`TypeMeta`]: its source name, IR type, and ordinal
/// field index in the struct body. Emitted (policy-gated) as a `%FieldInfo`
/// constant by the backend (RF-T4/RF-T6).
#[derive(Clone, PartialEq, Debug)]
pub struct FieldMeta {
    pub name: String,
    pub ty: IrType,
    pub field_index: u32,
    /// N38: the function that answers for it (`FieldInfo.mQuery`).
    pub query: Option<String>,
}

/// One reflected method of a [`TypeMeta`]: its source name, mangled symbol, and
/// parameter count. Emitted (policy-gated) as a `%MethodInfo` constant by the
/// backend (RF-T7).
#[derive(Clone, PartialEq, Debug)]
pub struct MethodMeta {
    pub name: String,
    pub symbol: String,
    pub param_count: u32,
    /// N38: the function that answers for it and calls it (`MethodInfo.mQuery`).
    pub query: Option<String>,
}

/// One custom-attribute instance attached to a [`TypeMeta`] (custom-attributes.md
/// §2.2). Records the dense reflection id of the attribute's *class* plus its
/// const-folded constructor arguments. Owned data only — no lifetimes (an
/// `attr_type_id: u32` + `Vec<Const>`), so [`TypeMeta`] keeps holding only `Copy`
/// `IrType`s and the metadata lives entirely on the [`Module`].
///
/// **CA-T0 only declares this** (default-empty on every type); **CA-T1 collects**
/// the raw simple-name + args, **CA-T3 resolves + densifies** them into this
/// shape on the [`TypeMeta`] built by sema, and **CA-T4 emits** the matching
/// `%struct.AttributeInfo` table. Until CA-T3/T4, no `TypeMeta::attributes` is
/// ever non-empty, so the field is behavior-preserving plumbing.
#[derive(Clone, PartialEq, Debug)]
pub struct AttrMeta {
    /// The dense reflection type-id of the attribute *class* (v1 attribute types
    /// are classes — only `StructKind::Ref` mints a dense id). Resolved by sema
    /// via the same `type_id_of` map that backs `typeof(T).GetTypeId()`.
    pub attr_type_id: u32,
    /// The const-folded scalar constructor arguments. v1 stores only
    /// `Const::Int`/`Bool`/`Str` (folded from int/char/bool/string literals);
    /// `Float`/`Null`/`Undef` and non-literal args are dropped by the collector.
    pub args: Vec<Const>,
}

/// One per reflectable type. Recorded by sema (RF-T3) into [`Module::type_meta`]
/// and emitted (policy-gated) as a constant `%struct.Type` global by the backend
/// (RF-T4). Owned data only — no lifetimes, so [`IrType`] stays `Copy` and the
/// metadata lives entirely on the [`Module`].
#[derive(Clone, PartialEq, Debug)]
pub struct TypeMeta {
    /// The dense runtime type-id (matches the owning [`VtableDef::type_id`]).
    pub type_id: u32,
    /// For the backend to compute instance size + field offsets at emit time.
    pub struct_id: StructId,
    /// The simple type name, e.g. `"Dog"`.
    pub name: String,
    pub policy: ReflectPolicy,
    /// Class (heap, has `ClassVData`) vs value struct.
    pub is_ref: bool,
    /// Empty unless `policy.has(FIELDS)`.
    pub fields: Vec<FieldMeta>,
    /// Empty unless `policy.has(METHODS)`.
    pub methods: Vec<MethodMeta>,
    /// The type's custom-attribute instances (custom-attributes.md §2.2). **Empty
    /// unless** the policy gates them in (v1 piggybacks the FIELDS bit). **CA-T0
    /// only declares this field default-empty**; CA-T3 populates it (resolve +
    /// densify) and CA-T4 emits the `%struct.AttributeInfo` table from it, so it
    /// is dead (behavior-preserving) plumbing until then.
    pub attributes: Vec<AttrMeta>,
    /// N38: the function that answers for it (`Type.mQuery`).
    pub query: Option<String>,
}

impl TypeMeta {
    /// Construct a [`TypeMeta`] with no custom attributes (`attributes` empty) —
    /// the default for every reflectable type until CA-T3 populates it. Centralizes
    /// the `attributes: Vec::new()` default so future field-adds don't re-break every
    /// construction site (custom-attributes.md §3.2, R3). The real population site in
    /// sema (`assign_type_ids_and_meta`) builds the literal directly so CA-T3 can fill
    /// `attributes`; the test/AOT builders funnel through here.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        type_id: u32,
        struct_id: StructId,
        name: String,
        policy: ReflectPolicy,
        is_ref: bool,
        fields: Vec<FieldMeta>,
        methods: Vec<MethodMeta>,
    ) -> Self {
        Self {
            type_id,
            struct_id,
            name,
            policy,
            is_ref,
            fields,
            methods,
            attributes: Vec::new(),
            query: None,
        }
    }
}

/// A mutable module global (a `static` field). Emitted zero-initialized
/// unless it carries a constant initializer.
#[derive(Clone, PartialEq, Debug)]
pub struct GlobalDef {
    pub name: String,
    pub ty: IrType,
    /// N4: the field's constant initializer (`static int32 s = 30;`), already
    /// typed for `ty`; `None` = zero.
    pub init: Option<Const>,
}

/// A comptime member-emitting generator recorded by sema (comptime-breadth §4.1).
///
/// A `[Comptime, EmitGenerator]` static method that, when JIT-run at compile time,
/// appends Beef *source text* to its owning type (re-parsed as an `extension
/// Owner { … }` unit by the fixpoint loop). This record is **owned data only** —
/// no lifetimes, and no `StructId` held across emission rounds — so [`IrType`]
/// stays `Copy` and the cross-round routing key is the qualified name.
///
/// **CB-T2 declares this; CB-T3 populates `Module::emit_jobs`; CB-T4 consumes it**
/// in `newbf_comptime::run_emission`. Empty `emit_jobs` ⇒ the emission loop is a
/// no-op (the fast path), which is every current corpus program.
/// N33: the owner literal of a plain enum's emission generator (an enum has
/// no `StructId`) is this base plus the index of its job in
/// `Module::emit_jobs`.
pub const EMIT_ENUM_OWNER_BASE: u32 = 0x2000_0000;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct EmitJob {
    /// The owner's qualified name, e.g. `"Demo.Vec2"` — the cross-round routing
    /// key (StructIds shift between rounds, names do not).
    pub owner_qual_name: String,
    /// The generator's mangled symbol (a nullary `void` function) to JIT-run.
    pub symbol: String,
}

/// One heap-allocation **site** — the source location of a `new`/array/closure
/// allocation (memory-safety.md MS-T7 / §A7). Recorded by sema into
/// [`Module::alloc_sites`]; its **index** is the `site_id` (the third
/// `newbf_alloc` arg) the allocation carries. The backend emits the table as the
/// `__newbf_alloc_sites` global (+ `__newbf_alloc_sites_count`); the runtime guard
/// registers that table at startup and resolves `site_id → "<function> @
/// file:line"` for a UAF / double-free / leak report. Owned data only (no
/// lifetimes), so [`IrType`] stays `Copy` and the table lives on the [`Module`]
/// — mirroring [`Module::comptime`] / [`Module::emit_jobs`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AllocSite {
    /// The enclosing function's mangled name, e.g. `"Program.Main"`.
    pub function: String,
    /// The source file the `new` is in (path or logical name); empty if unknown.
    pub file: String,
    /// 1-based source line of the allocating expression.
    pub line: u32,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Module {
    pub name: String,
    pub structs: Vec<StructDef>,
    /// N20: structs whose fields sema placed itself (a `[Union]`, or a struct
    /// over one), by struct index. The backend lays such a struct out as
    /// opaque storage of `size` bytes aligned to `align` and addresses field
    /// `i` at byte `offsets[i]`. Default empty.
    pub explicit_layouts: std::collections::HashMap<u32, ExplicitLayout>,
    /// N42: the size of an object of each class (and of each struct), by
    /// struct index, without the room at its end: upstream's `InstanceSize`,
    /// and what an allocation of a class asks for.
    pub inst_sizes: std::collections::HashMap<u32, u64>,
    pub funcs: Vec<Function>,
    pub vtables: Vec<VtableDef>,
    pub globals: Vec<GlobalDef>,
    /// Mangled symbols of `[Comptime]` functions — code meant to run *at compile
    /// time*, not in the final program. The comptime evaluator JIT-evaluates each
    /// and folds its call sites into literals (then drops the function), so this
    /// list is what tells the fold pass which functions are compile-time only.
    /// Empty for any module without `[Comptime]` methods.
    pub comptime: Vec<String>,
    /// N41: where each call of one of those is written (`file:line`), by the
    /// file and the offset of the call's span; and where a generator is, by its
    /// symbol. Said when the method stops with a fault.
    pub comptime_calls: std::collections::HashMap<(u32, u32), String>,
    pub comptime_places: std::collections::HashMap<String, String>,
    /// Per-type reflection metadata, one [`TypeMeta`] per reflectable type.
    /// **Default empty** — a program with no reflectable types pays nothing.
    /// Populated by sema (RF-T3); emitted as Type globals by the backend
    /// (RF-T4). Dead until those tasks wire it.
    pub type_meta: Vec<TypeMeta>,
    /// Comptime member-emitting generators recorded by sema (comptime-breadth
    /// §4.1). **Default empty** — empty ⇒ `newbf_comptime::run_emission` is a
    /// no-op (the fast path), so every generator-free program pays nothing.
    /// **CB-T3 populates this**; CB-T4's fixpoint loop drives each job. Held as
    /// owned data (no lifetimes, no cross-round `StructId`) so [`IrType`] stays
    /// `Copy`.
    pub emit_jobs: Vec<EmitJob>,
    /// Heap-allocation site table (memory-safety.md MS-T7 / §A7), one
    /// [`AllocSite`] per `new`/array/closure allocation. The table **index** is
    /// the `site_id` that allocation passes as the third `newbf_alloc` arg; the
    /// backend emits it as `__newbf_alloc_sites` (+ `_count`) and the runtime
    /// guard registers it to resolve `site_id → "<function> @ file:line"` in a
    /// fault / leak report. **Default empty** — the first slice (and any
    /// allocation-free program) pays nothing; site_id `0` is the first real entry
    /// when present. Mirrors [`Module::comptime`] / [`Module::emit_jobs`] (owned
    /// data, no lifetimes, so [`IrType`] stays `Copy`). Release omits the table.
    pub alloc_sites: Vec<AllocSite>,
    /// Lowering-time diagnostics (N4: an unresolved bare name in a body). A
    /// non-empty list means the program is in error; `run_emission` surfaces
    /// these with its own diagnostics. **Default empty.**
    pub diagnostics: Vec<String>,
    /// N32: the `Type`s of non-class types a program names in `typeof`
    /// (primitives, value structs, enums), one constant `%struct.Type` global
    /// each, so `typeof(int) != typeof(float)`. **Default empty**: a program
    /// that reflects on no such type pays nothing.
    pub value_types: Vec<ValueTypeMeta>,
    /// N36: box classes: the dense type id of each, and the global of the
    /// `Type` of the value in it, which a lookup by the id gives.
    pub box_types: Vec<(u32, String)>,
}

/// N32: a non-class type's `Type` global (see [`Module::value_types`]).
#[derive(Clone, PartialEq, Debug)]
pub struct ValueTypeMeta {
    /// The global's symbol, e.g. `"int$vtype"`.
    pub global: String,
    /// The display name (`"int"`, `"Point"`).
    pub name: String,
    /// The value struct, for its size from the DataLayout; `None` for a
    /// primitive (whose size is `size`).
    pub struct_id: Option<StructId>,
    pub size: u32,
    /// `Type.mFlags` (bit 1 primitive, bit 2 union, bit 3 enum).
    pub flags: u32,
    /// `Type.mTypeId`: distinct per value type, outside the class registry.
    pub type_id: u32,
    /// N38: its fields and methods, when the program reflects on it.
    pub fields: Vec<FieldMeta>,
    pub methods: Vec<MethodMeta>,
    pub query: Option<String>,
}

/// N20: a struct layout computed by sema (see [`Module::explicit_layouts`]).
/// `size` excludes tail padding (upstream's `sizeof`).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct ExplicitLayout {
    pub offsets: Vec<u64>,
    pub size: u64,
    pub align: u64,
}

impl Module {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            structs: Vec::new(),
            explicit_layouts: std::collections::HashMap::new(),
            inst_sizes: std::collections::HashMap::new(),
            funcs: Vec::new(),
            vtables: Vec::new(),
            globals: Vec::new(),
            comptime: Vec::new(),
            comptime_calls: std::collections::HashMap::new(),
            comptime_places: std::collections::HashMap::new(),
            type_meta: Vec::new(),
            emit_jobs: Vec::new(),
            alloc_sites: Vec::new(),
            diagnostics: Vec::new(),
            value_types: Vec::new(),
            box_types: Vec::new(),
        }
    }

    /// Register a class vtable global.
    pub fn add_vtable(&mut self, def: VtableDef) {
        self.vtables.push(def);
    }

    /// Record one type's reflection metadata. Sema calls this (RF-T3) after
    /// monomorphization + vtable layout, so field indices and method symbols are
    /// final; the backend (RF-T4) iterates `type_meta` to emit Type globals.
    pub fn add_type_meta(&mut self, meta: TypeMeta) {
        self.type_meta.push(meta);
    }

    /// Register a mutable module global (a `static` field).
    pub fn add_global(&mut self, g: GlobalDef) {
        self.globals.push(g);
    }

    /// Register an aggregate layout, returning its [`StructId`] handle.
    pub fn add_struct(&mut self, def: StructDef) -> StructId {
        let id = StructId(self.structs.len() as u32);
        self.structs.push(def);
        id
    }

    /// The layout behind a [`StructId`] (ids come only from
    /// [`add_struct`](Self::add_struct) on this same module).
    pub fn struct_def(&self, id: StructId) -> &StructDef {
        &self.structs[id.0 as usize]
    }

    pub fn add_function(&mut self, f: Function) {
        self.funcs.push(f);
    }

    /// Declare a body-less external function (FFI import / runtime shim).
    pub fn declare_extern(
        &mut self,
        name: impl Into<String>,
        params: Vec<crate::func::Param>,
        ret: crate::ty::IrType,
    ) {
        self.funcs.push(Function {
            name: name.into(),
            params,
            ret,
            blocks: Vec::new(),
            insts: Vec::new(),
            is_extern: true,
        });
    }
}
