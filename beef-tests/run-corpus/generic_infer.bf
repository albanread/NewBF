// expect: 0
// N8: generic method type arguments inferred from the call's arguments, as
// upstream: `Max(a, b)` for `T Max<T>(T a, T b)` — bare, qualified static,
// through `ref`, from literals / locals / `var` locals / casts — and still
// spelled explicitly where wanted. Returns a bit per failed check.
class Util {
	public static T Max<T>(T a, T b) where T : IComparable<T> { return a > b ? a : b; }
}
class Program {
	static T Pick<T>(bool first, T a, T b) { return first ? a : b; }
	static void Swap<T>(ref T a, ref T b) { T t = a; a = b; b = t; }
	static T Max<T>(T a, T b) { return a > b ? a : b; }
	public static int32 Main() {
		int32 bad = 0;
		if (Pick(true, 3, 4) != 3) { bad += 1; }
		if (Pick<int32>(false, 3, 4) != 4) { bad += 2; }
		float f = Pick(false, 1.5f, 2.5f);
		if (f != 2.5f) { bad += 4; }
		int32 x = 1; int32 y = 2;
		Swap(ref x, ref y);
		if (x != 2 || y != 1) { bad += 8; }
		if (Max(x, y) != 2) { bad += 16; }
		var v = 7;
		if (Util.Max(v, 4) != 7) { bad += 32; }
		double d = Util.Max(2.5, (double)x);
		if (d != 2.5) { bad += 64; }
		return bad;
	}
}
