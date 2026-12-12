// NewBF corlib — System.Compiler (comptime emission surface, CB-T3/CB-T4).
//
// The minimal compile-time emission API a `[Comptime, EmitGenerator]` method
// uses to append Beef *source text* to its owning type (comptime-breadth §3.2,
// §5.2). v1 is **primitives-only** — no `Type`, no `StringView`, no `typeof`
// (none of which the emission path lowers yet); the user calls
// `Compiler.EmitTypeBody(text)` and sema (CB-T3) injects the owner-id literal,
// rewriting the call to the host runtime shim `__newbf_ct_emit(ownerId, ptr,
// len)`. The shim is bound into the comptime JIT as an ORC absolute symbol
// (newbf-comptime/emit.rs) and drains emitted text into a thread-local sink the
// CB-T4 fixpoint loop reads.
//
// IMPORTANT: `EmitTypeBody`'s body below is **never executed**. CB-T3 rewrites
// every `Compiler.EmitTypeBody(text)` call inside an emit generator into a
// direct `__newbf_ct_emit(...)` call, so the call never reaches this method at
// runtime — the body exists purely so the call PARSES and type-checks. The
// `[LinkName("__newbf_ct_emit")]` extern declares the shim symbol with the exact
// C ABI sema lowers to (`void(i32, char8*, i32)`), matching the host
// `__newbf_ct_emit(i32 owner_type_id, *const u8 ptr, i32 len)` signature.
//
// Rides the prelude exactly like Type.bf: a duplicate of a corpus `Compiler`
// type is skipped by `register_type_struct` (first/prelude wins), and `analyze`
// (which never loads the prelude) sees no cross-file duplicate — so adding this
// keeps the verify corpus at 154/154.
static class Compiler {
	// The host runtime shim. Resolved by an absolute-symbol definition in the
	// comptime JIT (newbf-comptime); never a process export. `char8*` + `int32`
	// match how sema lowers `text.Ptr` / `text.Len` and the host shim's
	// `(*const u8, i32)` parameters.
	[LinkName("__newbf_ct_emit")]
	public static extern void Comptime_Emit(int32 ownerTypeId, char8* textPtr, int32 textLen);

	// The user-facing emit op. The owner-id arg is INJECTED by sema (CB-T3) — a
	// `[Comptime, EmitGenerator]` body writes `EmitTypeBody(text)` and sema
	// rewrites it to `__newbf_ct_emit(<owner-id literal>, text.Ptr, text.Len)`.
	// This body is therefore unused (see the file header); it is a stub purely
	// so the call parses + verifies.
	[Comptime]
	public static void EmitTypeBody(String text) { }

	// N29: upstream's spelling, `EmitTypeBody(typeof(Self), text)`, and
	// `EmitAddInterface(type, typeof(IFace))`. Inside a generator or an
	// `IComptimeTypeApply.ApplyToType` body sema rewrites both to the shim;
	// these stubs exist so the calls parse and resolve elsewhere.
	[Comptime]
	public static void EmitTypeBody(Type owner, String text) { }
	[Comptime]
	public static void EmitAddInterface(Type owner, Type iface) { }

	// N35: the end of the generator NewBF makes of a `Compiler.Mixin(expr)`
	// whose text is not a literal: hands the text to the compiler.
	[Comptime]
	public static void __MixinText(String text)
	{
		Comptime_Emit(-1, text.Ptr(), (int32)text.Length());
	}
}

// N29: an attribute implementing this runs `ApplyToType` at compile time on
// each type it is applied to (`[Widget] struct S { }`); the method's
// `Compiler.EmitTypeBody`/`EmitAddInterface` calls emit into that type.
interface IComptimeTypeApply {
	void ApplyToType(Type type);
}

// N30: an attribute implementing this runs `ApplyToMethod` at compile time
// on each method it is applied to; `Compiler.EmitMethodEntry(method, text)`
// and `EmitMethodExit(method, text)` add code that runs when the method is
// entered and when it returns (the result is `@return`). NewBF runs the
// body in a generator with `method` bound to a `__NewBFMethodApply`.
interface IComptimeMethodApply {
	void ApplyToMethod(MethodInfo method);
}

// N30: an attribute implementing this runs `OnFieldInit` at compile time on
// each field it is on; its `Compiler.EmitTypeBody` emits into the field's
// type. NewBF runs the body in a generator with the field bound to a
// `__NewBFFieldApply` and `prev` null.
interface IOnFieldInit {
	void OnFieldInit(FieldInfo fieldInfo, void* prev);
}
