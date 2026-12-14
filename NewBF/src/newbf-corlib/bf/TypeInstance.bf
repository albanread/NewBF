// NewBF corlib: which `Type` is a `TypeInstance` (N47): that of a class, a
// struct, an enum or an array, and no number's, pointer's or sized array's.
// The checker writes `t as TypeInstance` and `t is TypeInstance` with it. Left
// out of a program that does not say `TypeInstance`.
struct TypeInstances {
	public static Type Of(Type t) {
		if ((Object)t == null || t.IsPrimitive || t.IsPointer || t.IsSizedArray) { return null; }
		return t;
	}
}
