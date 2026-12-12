// expect: 0
// N32: a distinct `Type` per primitive, value struct and enum: `typeof(int)
// != typeof(float)`, names, `Size`, `IsPrimitive`, `IsUnion`, `IsEnum`,
// `IsValueType`; `typeof(T)` of a generic argument is the same Type. (`int`
// and `int64` are one type in NewBF, so they share one Type.)
using System;
struct Pt { public int mX; public int mY; }
[Union] struct U { public int32 a; public float b; }
enum Col { Red, Green }
class C {}
class Program {
	static Type Of<T>() => typeof(T);
	public static int32 Main() {
		int32 bad = 0;
		if (typeof(int) == typeof(float)) bad |= 1;
		if (typeof(int) != typeof(int)) bad |= 2;
		if (typeof(int) != Of<int>()) bad |= 4;
		String s = scope .();
		typeof(float).ToString(s);
		if (s != "float") bad |= 8;
		if (!typeof(int32).IsPrimitive || typeof(Pt).IsPrimitive) bad |= 16;
		if (typeof(Pt).Size != 16 || typeof(double).Size != 8) bad |= 32;
		if (!typeof(U).IsUnion || typeof(Pt).IsUnion) bad |= 64;
		if (!typeof(Col).IsEnum || typeof(Col) == typeof(int32)) bad |= 128;
		if (typeof(C).IsValueType || !typeof(Pt).IsValueType) bad |= 256;
		s.Clear(); typeof(Pt).ToString(s);
		if (s != "Pt") bad |= 512;
		return bad;
	}
}
