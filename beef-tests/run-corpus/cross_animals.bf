// expect: 0
// N37: overrides and interface properties over an array of a base class,
// globals, extension methods, a ring, owned dictionary keys, fixed-point
// operators, a `defer` per round of a loop, boxes by type, bit tricks.
using System;
using System.Collections;
interface IAn { void Say(String s); int Legs { get; } }
class An : IAn { public virtual void Say(String s) { s.Append("?"); } public virtual int Legs => 4; }
class Dg : An { public override void Say(String s) { s.Append("woof"); } }
class Bd : An { public override void Say(String s) { base.Say(s); s.Append("tweet"); } public override int Legs { get { return base.Legs / 2; } } }
extension An { public int Ex => Legs * 10; public void Loud(String s) { Say(s); s.Append("!"); } }
static { public static int sGl = 7; public static int GlF(int a) => a + sGl; }
static class Xt { public static bool IsBig(this int v, int lim = 10) => v > lim; public static void Rep(this String s, int n) { String c = scope .(s); for (int i < n) s.Append(c); } public static T Fst<T>(this List<T> l) => l[0]; }
class Ring<T> { T[4] b; int h, n; public bool Put(T v) { if (n == 4) return false; b[(h + n++) % 4] = v; return true; } public bool Take(out T v) { if (n == 0) { v = default; return false; } v = b[h]; h = (h + 1) % 4; n--; return true; } public int N => n; }
class Inv { Dictionary<String, int> q = new .() ~ DeleteDictionaryAndKeys!(_); public void Add(StringView k, int c) { String key = scope .(k); if (q.ContainsKey(key)) { q[key] += c; } else { q[new String(k)] = c; } } public int Get(String k) { if (q.TryGetValue(k, let v)) return v; return 0; } public int Tot { get { int t = 0; for (let kv in q) t += kv.value; return t; } } }
struct Fx { int32 r; public this(int i) { r = (int32)i << 8; } this(int32 x, bool b) { r = x; } public static Fx operator*(Fx a, Fx b) => Fx((int32)(((int64)a.r * b.r) >> 8), true); public static Fx operator+(Fx a, Fx b) => Fx(a.r + b.r, true); public static Fx operator/(Fx a, Fx b) => Fx((int32)(((int64)a.r << 8) / b.r), true); public int ToI => r >> 8; public float ToF => r / 256f; }
class Program {
	static int32 sBad = 0;
	static void T(StringView n, bool ok) { if (ok) return; sBad++; Console.WriteLine("BAD {}", n); }
	static T Add<T>(T a, T b) where T : operator T + T { return a + b; }
	static int Legs<T>(T[] a) where T : IAn { int n = 0; for (let x in a) n += x.Legs; return n; }
	static int sD; struct Tk { public int id; public void Dispose() { sD = sD * 10 + id; } }
	static int DD() { Tk a = .() { id = 1 }, b = .() { id = 2 }; defer a.Dispose(); defer b.Dispose(); for (int i in 3...4) { Tk c = .() { id = i }; defer c.Dispose(); } return sD; }
	static String Nm(int d, String o) { String s; switch (d) { case 1: s = "one"; case 2: s = "two"; default: s = "many"; } o.Append(s); return o; }
	static int32 Main() {
		An[] zoo = scope .(scope Dg(), scope Bd(), scope An()); String s = scope .(); for (let a in zoo) { a.Say(s); s.Append(a.Legs); s.Append(' '); } T(s, s == "woof4 ?tweet2 ?4 "); T("legs", Legs<An>(zoo) == 10 && zoo[1].Ex == 20);
		s.Clear(); zoo[0].Loud(s); T(s, s == "woof!"); IAn ia = zoo[1]; T("ia", ia.Legs == 2);
		T("gl", GlF(1) == 8);
		sGl = 1; T("gl2", GlF(1) == 2);
		T("ext", 11.IsBig() && !3.IsBig() && 3.IsBig(2));
		String r = scope .("ab"); r.Rep(2); T(r, r == "ababab"); let rg = scope Ring<int8>(); for (int8 i < 6) rg.Put(i); T("ring", rg.N == 4 && rg.Take(let r0) && r0 == 0 && rg.Put(9) && rg.N == 4);
		int8 last = 0; while (rg.Take(let v)) last = v; T("ring2", last == 9 && rg.N == 0);
		let iv = scope Inv(); iv.Add("a", 2); iv.Add("b", 3); iv.Add("a", 5); T("inv", iv.Get("a") == 7 && iv.Get("zz") == 0 && iv.Tot == 10);
		Fx f = Fx(3) * Fx(2) + Fx(1) / Fx(2); T("fx", f.ToI == 6 && f.ToF == 6.5f);
		T("add", Add(2, 3) == 5 && Add(1.5f, 1f) == 2.5f && Add<Fx>(Fx(1), Fx(2)).ToI == 3);
		T("dd", DD() == 34 && sD == 3421);
		s.Clear(); Nm(2, s); Nm(5, s); T(s, s == "twomany");
		List<List<int>> ll = scope .(); for (int i < 3) { let l = new List<int>(); for (int j <= i) l.Add(i * j); ll.Add(l); } int t = 0; for (let l in ll) for (let x in l) t += x; T("ll", t == 7 && ll[2][1] == 2);
		ll[2][1] = 10; ll[2][2] += 1; T("ll2", ll[2][1] == 10 && ll[2][2] == 5);
		for (let l in ll) delete l; Object[] ob = scope .("s", 3, 2.5, 'c', true, null); int kinds = 0; for (let o in ob) { if (o is String) kinds += 1; if (o is int) kinds += 10; if (o is double) kinds += 100; if (o is char8) kinds += 1000; if (o is bool) kinds += 10000; if (o == null) kinds += 100000; } T("ob", kinds == 111111);
		#if DEBUG || !DEBUG
		t = 1;
		#else
		t = 2;
		#endif
		T("if", t == 1);
		uint8[] by = scope .(1, 2, 3, 4); uint32 le = 0; for (int i < 4) le |= (uint32)by[i] << (i * 8); T("le", le == 0x04030201);
		T("le2", *(uint32*)&by[0] == 0x04030201);
		int bits = 0; for (uint32 x = 0xF0F0; x != 0; x &= x - 1) bits++; T("pop", bits == 8);
		int32 a32 = int32.MaxValue; a32++; T("wrap", a32 == int32.MinValue);
		int64 m1 = -1; T("ushr", (uint64)m1 >> 60 == 15 && m1 >> 60 == -1);
		float fs = 0; for (int i in 1...4) fs += 1f / i; T("fs", Math.Abs(fs - 2.0833333f) < 1e-5f);
		T("mod", -7 % 3 == -1 && 7 % -3 == 1 && -7 / 3 == -2 && 5.5 % 2 == 1.5);
		return sBad;
	}
}
