//! `newbf-corlib` — the NewBF standard library.
//!
//! Holds the Beef-side standard library as runnable `.bf` source (ported
//! from `E:\beef\BeefLibs\corlib\src\`), compiled by our own compiler —
//! *not* compiler bootstrap. The `System` namespace: `Object`,
//! `ValueType`, `Type`, `String`, the collections, `Math`, `Result`,
//! reflection, IO, threading, and the allocator interfaces.
//!
//! The `.bf` sources live under `bf/` (added during the corlib port,
//! SPRINTS.md Sprint 28+); this crate is the thin Rust shim that locates
//! and registers them with the driver.

/// The standard-library prelude: `(filename, source)` for each `bf/*.bf`,
/// embedded at compile time. The compiler prepends these (parsed) before the
/// user's program and lowers them together — composed at the AST, lowered once
/// (see `docs/STDLIB.md`). Order is dependency-respecting (lowest layer first).
pub fn prelude() -> &'static [(&'static str, &'static str)] {
    &[
        ("Internal.bf", include_str!("../bf/Internal.bf")),
        ("String.bf", include_str!("../bf/String.bf")),
        ("Primitives.bf", include_str!("../bf/Primitives.bf")),
        ("Format.bf", include_str!("../bf/Format.bf")),
        // System.Reflection.FieldInfo — a reflected field's metadata (RF-T6). A
        // value `struct` whose layout mirrors the emitted `%struct.FieldInfo`.
        // `Type.mFields` is `FieldInfo*`, so it must register BEFORE `Type.bf`.
        ("FieldInfo.bf", include_str!("../bf/FieldInfo.bf")),
        // System.Reflection.MethodInfo — a reflected method's metadata (RF-T7). A
        // value `struct` whose layout mirrors the emitted `%struct.MethodInfo`.
        // `Type.mMethods` is `MethodInfo*`, so it must register BEFORE `Type.bf`.
        ("MethodInfo.bf", include_str!("../bf/MethodInfo.bf")),
        // System.Reflection.AttributeInfo — a reflected custom attribute's
        // metadata (CA-T2). A value `struct` whose layout mirrors the emitted
        // `%struct.AttributeInfo` ({i32, i32, ptr}). `Type.mAttributes` is
        // `AttributeInfo*`, so it MUST register BEFORE `Type.bf`.
        ("AttributeInfo.bf", include_str!("../bf/AttributeInfo.bf")),
        // System.Attribute — the conventional base class for user attribute types
        // (CA-T2). An empty `class` (NOT a struct — must resolve to `IrType::Ref`
        // for a `: Attribute` base clause to be recorded). No corlib dependents,
        // so order is free; placed here before any user code.
        ("Attribute.bf", include_str!("../bf/Attribute.bf")),
        // System.Type — the reflection metatype (RF-T4). A value `struct` whose
        // layout mirrors the emitted `%struct.Type`; uses `char8*` + `FieldInfo`
        // + `MethodInfo`, so it lands after Internal/String/FieldInfo/MethodInfo
        // and before any consumer.
        ("Type.bf", include_str!("../bf/Type.bf")),
        // System.Reflection stubs (RF-T7): the `BindingFlags` flag-enum stub,
        // plus a doc note reconciling the global metatype `MethodInfo` as the
        // facade's `System.Reflection.MethodInfo` (simple-name dedup would drop a
        // namespaced redeclaration). Rides the prelude; no consumer in v1.
        ("Reflection.bf", include_str!("../bf/Reflection.bf")),
        // System.Compiler — the comptime emission surface (comptime-breadth
        // §3.2, CB-T3). A `static class` whose `EmitTypeBody(text)` call sema
        // rewrites to the `__newbf_ct_emit` host shim; rides the prelude like
        // Type.bf (a duplicate corpus `Compiler` is skipped at registration).
        ("Compiler.bf", include_str!("../bf/Compiler.bf")),
        ("Console.bf", include_str!("../bf/Console.bf")),
        ("Pool.bf", include_str!("../bf/Pool.bf")),
        ("Handle.bf", include_str!("../bf/Handle.bf")),
        // System.Collections.IEnumerator<T> / IEnumerable<T> (N3) — the
        // upstream interface pair (MIT, BeefyTech). Before List.bf, whose
        // `List<T> : IEnumerable<T>` names it; `Result<T>` (its GetNext return)
        // resolves by name regardless of prelude order.
        ("IEnumerator.bf", include_str!("../bf/IEnumerator.bf")),
        ("List.bf", include_str!("../bf/List.bf")),
        // N6: Dictionary<K, V> (upstream's API, open addressing).
        ("Dictionary.bf", include_str!("../bf/Dictionary.bf")),
        ("HashSet.bf", include_str!("../bf/HashSet.bf")),
        ("IO.bf", include_str!("../bf/IO.bf")),
        // N4/DE-T0: the `event` backing store (verbs hand-emitted in sema).
        ("Delegate.bf", include_str!("../bf/Delegate.bf")),
        // N6: Action / Action<T…> / Func<…> / Predicate<T> (generic delegates).
        ("Func.bf", include_str!("../bf/Func.bf")),
        ("Probe.bf", include_str!("../bf/Probe.bf")),
        ("Option.bf", include_str!("../bf/Option.bf")),
        // System.Result<T,E> / Result<T> — the canonical Result ADT (MX-T5,
        // mixins.md §3.7). A generic layoutable payload enum with `Unwrap`/`Value`
        // (`.Err → default`, NO FatalError in v1). Monomorph keys are by simple
        // name, so this is the one `Result` the whole corpus resolves to; corpus
        // fixtures USE it (like `Option`) rather than re-declaring it. MX-T6's
        // `Try!` builds on this type.
        ("Result.bf", include_str!("../bf/Result.bf")),
        ("Math.bf", include_str!("../bf/Math.bf")),
    ]
}
