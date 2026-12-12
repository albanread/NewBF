// expect: 0
// N24: `foreach` over a fixed-size array (upstream Loops, SizedArrays): each
// element in turn, `in ref a` binds the element itself, `@x` is the index,
// `break`/`continue` work, and an empty `T[0]` runs no pass.
struct P { public int32 mA; public int32 mB; }
class Program {
	struct Holder { public int32[3] mVals; }
	static int32 SumOf(int32[3] v) {
		int32 t = 0;
		for (let x in v) t += x;
		return t;
	}
	public static int32 Main() {
		int32 bad = 0;
		int32[4] a = .(1, 2, 3, 4);
		int32 s = 0;
		for (var x in a) s += x;
		if (s != 10) bad |= 1;
		for (var x in ref a) x *= 2;
		if (a[0] != 2 || a[3] != 8) bad |= 2;
		P[2] ps = default;
		for (var p in ref ps) { p.mA = 3; p.mB = @p; }
		if (ps[0].mA != 3 || ps[1].mA != 3 || ps[1].mB != 1) bad |= 4;
		int idx = 0;
		for (var x in a) { if (@x != idx) bad |= 8; idx++; }
		P[0] z = default;
		for (var p in z) bad |= 16;
		s = 0;
		for (var x in a) {
			if (x == 4) continue;
			if (x == 8) break;
			s += x;
		}
		if (s != 8) bad |= 32;
		Holder h = default;
		h.mVals = .(4, 5, 6);
		if (SumOf(h.mVals) != 15) bad |= 64;
		s = 0;
		for (var x in h.mVals) s += x;
		if (s != 15) bad |= 128;
		return bad;
	}
}
