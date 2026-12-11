// expect: 0
// N12: multi-dimensional arrays `T[,]`: `new T[a, b]`, `new .[,]((…), (…))`
// target-typed by a return type or a local, `a[i, j]` read and write,
// `GetLength(d)`, `Count` (all elements), rank 3, `delete`; plus `new .(…)`
// for a `T[]` return and `Make()[i]` on a returned fixed-size array.
using System;
class Program {
	static float[,] Table() => new .[,] ((0, 1, 2, 3), (10, 11, 12, 13), (20, 21, 22, 23));
	static int32[] Three() => new .(7, 8, 9);
	static int32[3] Sized() { int32[3] r = .(4, 5, 6); return r; }
	static int32 Sum(int32[,] g) {
		int32 s = 0;
		for (int i < g.GetLength(0)) {
			for (int j < g.GetLength(1)) { s += g[i, j]; }
		}
		return s;
	}
	public static int32 Main() {
		int32 bad = 0;
		int32[,] g = new int32[2, 3];
		for (int i < 2) { for (int j < 3) { g[i, j] = (int32)(i * 10 + j); } }
		if (g[1, 2] != 12 || g[0, 1] != 1) { bad += 1; }
		if (g.Count != 6 || g.GetLength(0) != 2 || g.GetLength(1) != 3) { bad += 2; }
		if (Sum(g) != 0 + 1 + 2 + 10 + 11 + 12) { bad += 4; }
		g[1, 0] += 5;
		if (g[1, 0] != 15) { bad += 8; }
		delete g;
		float[,] t = Table();
		if (t[2, 3] != 23 || t[1, 0] != 10 || t.GetLength(1) != 4) { bad += 16; }
		delete t;
		int32[,] l = new .[,] ((1, 2), (3, 4));
		if (l[1, 1] * l[0, 1] != 8) { bad += 32; }
		delete l;
		int64[,,] c = new int64[2, 3, 4];
		c[1, 2, 3] = 99;
		c[0, 0, 1] = 7;
		if (c[1, 2, 3] != 99 || c[0, 0, 1] != 7 || c.Count != 24 || c.GetLength(2) != 4) { bad += 64; }
		delete c;
		int32[] a = Three();
		if (a[2] != 9 || a.Count != 3) { bad += 128; }
		delete a;
		if (Sized()[1] != 5) { bad += 256; }
		return bad;
	}
}
