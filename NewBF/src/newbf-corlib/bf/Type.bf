// NewBF corlib — System.Type (reflection v1, RF-T4).
//
// A value `struct` (deliberately NOT a class — see reflection.md §4.5): a class
// instance carries a `$header` at field 0, which would shift every accessor's
// field index by one relative to the headerless `%struct.Type` constant the
// backend emits (`emit_metadata`). As a `struct`, its lowered layout has no
// `$header`, so its field order is BYTE-IDENTICAL to the emitted aggregate:
//
//   %struct.Type = type { i32, i32, i32, i32, i32, ptr, ptr, ptr, i32, ptr, ptr }
//   ;             mSize mTypeId mFlags mFieldCount mMethodCount mName mFields mMethods
//   ;                                          mAttrCount(i32) mAttributes(AttributeInfo*)
//
// `typeof(T)` returns `Ref(Type)` — a pointer to the per-type `%struct.Type`
// constant the backend emits — and these accessors `field_addr` through it. The
// corlib-`Type`-layout-vs-`%struct.Type` unit test pins this ABI contract.
//
// v1 surface: name + id + size always resolve (the always-on TYPE policy);
// the field table (mFields, gated by [Reflect(.Fields)]) is queryable at RF-T6
// via GetFieldCount/GetField; the method table (mMethods, [Reflect(.Methods)])
// is wired by RF-T7. `mFieldCount`/`mMethodCount` are 0 when stripped, so
// `GetFieldCount()` observes the strip differential.
//
// `mFields`/`mMethods` are typed `FieldInfo*`/`MethodInfo*` (not `void*`): each
// points at the policy-gated `[k x %FieldInfo]` / `[m x %MethodInfo]` array the
// backend emits, so `this.mFields[i]` / `this.mMethods[i]` stride by the
// element's ABI size (FieldInfo 16 bytes, MethodInfo 24 bytes — identical to
// `%struct.FieldInfo` / `%struct.MethodInfo`) and read the i-th entry by copy.
// The ABI is unchanged — both `void*` and the typed pointer lower to a bare
// `ptr`; the typed form just lets us index it.
struct Type {
	int32 mSize;
	int32 mTypeId;
	int32 mFlags;
	int32 mFieldCount;
	int32 mMethodCount;
	char8* mName;
	FieldInfo* mFields;
	MethodInfo* mMethods;
	// Custom attributes (CA-T2). APPENDED at indices 8/9 — existing field indices
	// (mFieldCount@3, mFields@6, mMethods@7) are unchanged. `mAttributes` is null
	// and `mAttrCount` 0 everywhere in CA-T2 (no attribute data emitted yet;
	// CA-T4 populates them from the policy-gated `[k x %AttributeInfo]` array).
	int32 mAttrCount;
	AttributeInfo* mAttributes;
	// N38: what Reflect.bf asks about the type; null when nothing is told.
	void* mQuery;

	// The type's simple name (a NUL-terminated `char8*` into .rodata): what is
	// behind the last `.` of its whole name, `mName` (N44), which is not in a
	// `<…>`. Compare it with `Internal.StrEq` (a char8*-vs-char8* compare), not
	// String.Equals.
	public char8* GetName() {
		char8* at = this.mName;
		if (at == null) { return at; }
		int depth = 0;
		for (char8* p = at; *p != 0; p++) {
			if (*p == '<' || *p == '(') { depth++; }
			else if (*p == '>' || *p == ')') { depth--; }
			else if (*p == '.' && depth == 0) { at = p + 1; }
		}
		return at;
	}
	// N40: upstream's: appended to `strBuffer` (N44: without its arguments).
	public void GetName(String strBuffer) {
		for (char8* p = GetName(); *p != 0 && *p != '<'; p++) { strBuffer.Append(*p); }
	}
	// N44: a Type formats as its whole name, as upstream's (`{obj.GetType()}`).
	public void ToString(String str) { str.Append(this.mName); }
	// The object instance size in bytes (the backend's `get_size`).
	public int32 GetSize() { return this.mSize; }
	// N32: mFlags bit 0 class, bit 1 primitive, bit 2 union, bit 3 enum
	// (the non-class Types come from `typeof` of a primitive, a value struct
	// or an enum, one global each). N42: bit 4 pointer, bit 5 array, bit 7
	// tuple, bit 8 array of a fixed size, bit 9 an enum whose cases hold
	// values. A variable of a class or an array holds a reference, which is
	// what `Size` is of.
	public int32 Size { get { return (this.mFlags & 1) != 0 ? 8 : this.mSize; } }
	public bool IsPrimitive { get { return (this.mFlags & 2) != 0; } }
	public bool IsUnion { get { return (this.mFlags & 4) != 0; } }
	public bool IsEnum { get { return (this.mFlags & (8 | 512)) != 0; } }
	public bool IsTypedPrimitive { get { return (this.mFlags & 8) != 0; } }
	public bool IsValueType { get { return (this.mFlags & (1 | 16 | 256 | 1024)) == 0; } }
	public bool IsObject { get { return (this.mFlags & 1) != 0; } }
	public bool IsStruct { get { return (this.mFlags & (1 | 2 | 8 | 16 | 256 | 1024)) == 0; } }
	public bool IsInterface { get { return (this.mFlags & 1024) != 0; } }
	public bool IsPointer { get { return (this.mFlags & 16) != 0; } }
	// (The type of a box is here that of what it holds.)
	public bool IsBoxed { get { return false; } }
	public bool IsArray { get { return (this.mFlags & 32) != 0; } }
	public bool IsSizedArray { get { return (this.mFlags & 256) != 0; } }
	public bool IsTuple { get { return (this.mFlags & 128) != 0; } }
	public bool IsNullable { get { return (this.mFlags & 64) != 0; } }
	// Of a primitive type, by its name.
	public bool IsFloatingPoint { get { return IsPrimitive && (mName[0] == 'f' || mName[0] == 'd'); } }
	public bool IsChar { get { return IsPrimitive && mName[0] == 'c'; } }
	public bool IsInteger { get { return IsPrimitive && (mName[0] == 'i' || mName[0] == 'u'); } }
	public bool IsIntegral { get { return IsInteger || IsChar; } }
	public bool IsSigned { get { return IsPrimitive && (mName[0] == 'i' || IsFloatingPoint); } }
	// N22: the byte size of an instance (a class: its whole object, header
	// included), what a custom allocator is asked for.
	public int32 InstanceSize { get { return (int32)this.mSize; } }
	// N22: upstream's class vtable pointer, which an `AllocObject` allocator
	// writes into the object's first word. NewBF writes the object header
	// itself once `AllocObject` returns, so this is null.
	public void* mTypeClassVData { get { return null; } }
	// The dense runtime type-id (stable per type; distinct across types).
	public int32 GetTypeId() { return this.mTypeId; }
	// N41: a `Type` as the key of a dictionary.
	public int GetHashCode() { return this.mTypeId; }
	// The number of reflected fields (0 unless the type is [Reflect(.Fields)]).
	public int32 GetFieldCount() { return this.mFieldCount; }
	// The number of reflected methods (0 unless [Reflect(.Methods)]).
	public int32 GetMethodCount() { return this.mMethodCount; }

	// The i-th reflected field's metadata (RF-T6). Indexes the policy-gated
	// `[k x %FieldInfo]` array `mFields` points at; `mFields[i]` strides by
	// FieldInfo's ABI size. For an out-of-range `i` (i < 0 or i >= count) or a
	// stripped/unmarked type (`mFields == null`), returns a sentinel/empty
	// FieldInfo (NUL name, offset 0, typeId -1) rather than dereferencing out of
	// bounds — never faults (reflection.md §9 RF-T6).
	public FieldInfo GetField(int i) {
		FieldInfo empty;
		empty.mName = null;
		empty.mOffset = 0;
		empty.mTypeId = -1;
		if (this.mFields == null) { return empty; }
		if (i < 0) { return empty; }
		if (i >= this.mFieldCount) { return empty; }
		return this.mFields[i];
	}

	// The i-th reflected method's metadata (RF-T7 — symmetric with GetField).
	// Indexes the policy-gated `[m x %MethodInfo]` array `mMethods` points at;
	// `mMethods[i]` strides by MethodInfo's ABI size. For an out-of-range `i`
	// (i < 0 or i >= count) or a stripped/unmarked type (`mMethods == null`),
	// returns a sentinel/empty MethodInfo (NUL name+symbol, paramCount -1) rather
	// than dereferencing out of bounds — never faults (reflection.md §9 RF-T7).
	public MethodInfo GetMethod(int i) {
		MethodInfo empty;
		empty.mName = null;
		empty.mSymbol = null;
		empty.mParamCount = -1;
		if (this.mMethods == null) { return empty; }
		if (i < 0) { return empty; }
		if (i >= this.mMethodCount) { return empty; }
		return this.mMethods[i];
	}

	// The number of custom attributes surfaced on this type (CA-T2). 0 unless the
	// type is [Reflect]-marked (the FIELDS policy gates attribute surfacing in
	// v1); 0 everywhere in CA-T2 (no attribute data emitted yet — CA-T4 fills it,
	// so this observes the strip differential exactly like GetFieldCount).
	public int32 GetCustomAttributeCount() { return this.mAttrCount; }

	// The i-th custom attribute's metadata (CA-T2 — symmetric with GetField).
	// Indexes the policy-gated `[k x %AttributeInfo]` array `mAttributes` points
	// at; `mAttributes[i]` strides by AttributeInfo's ABI size. For an
	// out-of-range `i` (i < 0 or i >= count) or a stripped/unmarked type
	// (`mAttributes == null`), returns a sentinel/empty AttributeInfo
	// (mAttrTypeId -1, no args) rather than dereferencing out of bounds — never
	// faults.
	public AttributeInfo GetCustomAttribute(int i) {
		AttributeInfo empty;
		empty.mAttrTypeId = -1;
		empty.mArgCount = 0;
		empty.mArgs = null;
		if (this.mAttributes == null) { return empty; }
		if (i < 0) { return empty; }
		if (i >= this.mAttrCount) { return empty; }
		return this.mAttributes[i];
	}
}
