// expect: 0
// N23: `typeof(A) == typeof(B)` is decided at compile time, so two
// different non-class types are never equal (they used to share one
// sentinel `Type` and compare equal). `decltype(e)` is the type of `e`.
// Classes compare by type id at run time.
struct V { public int a; }
class Program {
	class C {}
	class D : C {}
	static bool Same<T, U>() { return typeof(T) == typeof(U); }
	public static int32 Main() {
		int32 r = 0;
		if (typeof(int32) == typeof(float)) { r |= 1; }
		if (typeof(V) == typeof(int32)) { r |= 2; }
		if (typeof(int32) != typeof(int32)) { r |= 4; }
		if (!(typeof(V) == typeof(V))) { r |= 8; }
		if (Same<int32, float>() || !Same<int16, int16>()) { r |= 16; }
		Type c = typeof(C);
		if (c == typeof(D) || c != typeof(C)) { r |= 32; }
		int? a = null;
		int? b = 3;
		var n = a ?? b;
		if (typeof(decltype(n)) != typeof(int?) || typeof(decltype(r)) == typeof(int64)) { r |= 64; }
		return r;
	}
}
