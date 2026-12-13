// expect: 46
// N7: a generic delegate whose parameter is `List<T>` with a value-struct T
// (24 bytes: List sizes its slots by sizeof(T)), and a field of a struct
// rvalue (`xs[1].y`).
using System;
using System.Collections;
struct Pt {
	public int32 x;
	public int32 y; public int64 z1; public int64 z2;
	public this(int32 a, int32 b) { x = a; y = b; z1 = 0; z2 = 0; }
}
delegate int32 Fold<T>(List<T> items);
class Program {
	static int32 SumPts(List<Pt> ps) {
		int32 s = 0;
		for (let p in ps) s += p.x * 10 + p.y;
		return s;
	}
	public static int32 Main() {
		let l = scope List<Pt>();
		Pt a = .(1, 2); l.Add(a);
		Pt b = .(3, 4); l.Add(b); for (int i = 0; i < 20; i++) { Pt c = .(0, 0); l.Add(c); }
		Fold<Pt> f = Program.SumPts;
		Func<List<Pt>, int32> g = (xs) => (int32)(xs.Count() + xs[1].y);
		return f(l) + g(l) - 6 - 20;
	}
}
