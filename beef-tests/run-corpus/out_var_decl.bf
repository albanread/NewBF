// expect: 0
// N26: `out var x` / `out let x` declares x, typed by the callee's parameter
// (a generic owner's `out TValue` resolves under its monomorph).
using System.Collections;
class Program {
	struct Pt { public int32 mX; public int32 mY; }
	static bool Get(int32 k, out Pt p) { p = default; p.mX = k; p.mY = k * 2; return true; }
	static void Div(int32 a, int32 b, out int32 q, out int32 r) { q = a / b; r = a % b; }
	struct StructA { public static int sDiscardCount; public void ReturnValueDiscarded() { sDiscardCount++; } }
	static StructA MethodB(int a, out float b) { b = 100; return .(); }
	public static int32 Main() {
		int32 bad = 0;
		let d = scope Dictionary<int32, int64>();
		d[3] = 300000000000;
		if (!d.TryGetValue(3, out var v) || v != 300000000000) { bad |= 1; }
		if (Get(4, out let p) && p.mY != 8) { bad |= 2; }
		Div(17, 5, out var q, out var r);
		if (q != 3 || r != 2) { bad |= 4; }
		let names = scope Dictionary<String, int32>();
		names["a"] = 7;
		if (!names.TryGetValue("a", out var n) || n != 7) { bad |= 8; }
		// `.. var e`: declared, passed `out`, and the call yields it.
		var f = ref MethodB(12, .. var e);
		if (StructA.sDiscardCount != 1) { bad |= 16; }
		e += 23;
		if (e != (int)123 || f != (int)123) { bad |= 32; }
		return bad;
	}
}
