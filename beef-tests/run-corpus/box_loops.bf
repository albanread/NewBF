// expect: 0
// N37: an implicit box is the block's own: one made in a loop, a condition or
// a `=>` body is right for as long as it is used, and is freed. A `scope`
// object of an `if` in a loop is freed once, one of a `=>` body at all.
using System;
using System.Collections;
enum E { A, B }
interface IV { int V(); }
struct SV : IV { public int v; public int V() => v; }
class D { public int n; public this(int x) { n = x; Program.sLive++; } public ~this() { Program.sLive--; } }
class Program {
	static int H(Object o) { if (o is int) return (int)o; if (o is E) return 100 + (int)(E)o; return -1; }
	static int Ex(int i) => H(i);
	static void Ad(List<Object> l, int i) => l.Add(i);
	static int IV_(IV i) => i.V();
	public static int32 sLive = 0;
	static int Use(D d) => d.n;
	static int One() => Use(scope D(5));
	static int32 Cond() {
		int t = 0;
		for (int i < 3) { if (i == 0) t += Use(scope D(i + 1)); if (sLive != (i == 0 ? 1 : 0)) return 20; }
		for (int i < 4) { int z = i == 1 ? Use(scope D(i)) : 0; t += z; }
		if (sLive != 0 || t != 2) return 21;
		if (One() != 5 || sLive != 0) return 22;
		return 0;
	}
	static int32 Main() {
		List<Object> l = scope .();
		int t = 0;
		for (int i < 3) { Object o = i; if (i == 1) { o = E.B; } t = t * 1000 + H(o); if (i == 1) continue; }
		if (t != 101002) return 1;
		for (int i < 3) t = H(i);
		if (t != 2) return 2;
		{ l.Add(1); l.Add(E.B); l.Add(2.5f); String s = scope .(); for (var x in l) s.AppendF($"{x} "); if (s != "1 B 2.5 ") return 3; l.Clear(); }
		if (Ex(7) != 7) return 4;
		SV s = .() { v = 3 };
		for (int i < 2) { s.v = i; IV iv = s; if (iv.V() != i || IV_(s) != i) return 5; }
		int? n = 5; Object on = n; n = null; Object om = n; if (on == null || (int)on != 5 || om != null) return 6;
		Object last = null;
		for (int i < 4) { if (last != null && (int)last != i - 1) return 7; last = i; }
		if ((int)last != 3) return 8;
		for (int i < 3) if (i == 1) return Cond();
		return 0;
	}
}
