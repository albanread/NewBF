// expect: 0
// N11: fixed-size arrays `T[N]`: locals, fields, parameters, returns, `.Count`,
// `.(…)` initializers (a tuple element fills a nested array), `int[3][2]` as
// three `int[2]`s, `&a[i]`, through a struct pointer; and the count loop
// `for (int i < n)`, whose body was skipped.
using System;
struct Holder {
	public float[2] mF;
	public int32[3] mI;
}
class Program {
	static float Sum(float[2] v) => v[0] + v[1];
	static int32[3] Make() { int32[3] r = default; r[0] = 1; r[1] = 2; r[2] = 3; return r; }
	public static int32 Main() {
		int32 bad = 0;
		int[4] a = default;
		a[1] = 5;
		a[3] = a[1] * 2;
		if (a[3] != 10 || a[0] != 0) bad += 1;
		if (a.Count != 4) bad += 2;
		int[4] b = a;
		b[0] = 9;
		if (a[0] != 0 || b[0] != 9) bad += 4;
		Holder h = default;
		h.mF[1] = 2.5f;
		h.mF[0] = 1.5f;
		if (Sum(h.mF) != 4.0f) bad += 8;
		var m = Make();
		if (m[2] != 3) bad += 16;
		for (int i = 0; i < a.Count; i++) a[i] = i;
		if (a[2] != 2) bad += 32;
		int* p = &a[1];
		*p = 77;
		if (a[1] != 77) bad += 64;
		bad += P2.Main2() * 128;
		return bad;
	}
}
class P2 {
	public static int32 Main2() {
		int32[3] a = .(1, 2, 3);
		float[2][2] m = .(.(1, 2), .(3, 4));
		if (a[2] != 3 || m[1][0] != 3) return 1;
		int[3][2] g = .((1, 2), (3, 4), (5, 6));
		if (g.Count != 3 || g[0].Count != 2 || g[2][1] != 6 || g[1][0] != 3) return 2;
		int s = 0;
		for (int i < g.Count) s += g[i][0];
		if (s != 9) return 3;
		Holder h = default;
		Holder* hp = &h;
		hp.mI[2] = 4;
		hp.mI[2] += 1;
		if (h.mI[2] != 5) return 4;
		return 0;
	}
}
