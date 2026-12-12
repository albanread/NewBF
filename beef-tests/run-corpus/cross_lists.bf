// expect: 0
// N37: structs in fixed arrays of a class, hooks and properties through
// `base`, a linked list with its own enumerator, boxes by type, closures kept
// in a list.
using System;
using System.Collections;
enum Dir { N, E, S, W; public Dir Turn => (Dir)(((int)this + 1) & 3); public static Dir Parse(char8 c) { switch (c) { case 'N': return .N; case 'E': return .E; case 'S': return .S; default: return .W; } } }
struct Cell { public Dir d; public bool on; public uint8 v; public int16 w; public (int a, float b) t; }
class Grid { public Cell[9] c; public Cell* At(int x, int y) => &c[y * 3 + x]; public int Count(delegate bool(Cell) p) { int n = 0; for (int y < 3) for (int x < 3) if (p(c[y * 3 + x])) n++; return n; } }
struct Opt<T> where T : struct { T v; bool has; public this(T x) { v = x; has = true; } public T Or(T d) => has ? v : d; }
class Base { public int x; protected virtual void Hook() { x = 1; } public void Run() { Hook(); } public virtual int Prop { get { return 1; } set { x = value; } } }
class Der : Base { protected override void Hook() { base.Hook(); x += 10; } public override int Prop { get { return base.Prop + 1; } set { base.Prop = value * 2; } } }
class LL<T> : IEnumerable<T> { public class Nd { public T v; public Nd nx; } public Nd hd; public ~this() { while (hd != null) { let n = hd; hd = n.nx; delete n; } } public void Add(T v) { hd = new Nd() { v = v, nx = hd }; } public En GetEnumerator() => En(hd); public struct En : IEnumerator<T> { Nd n; public this(Nd a) { n = a; } public Result<T> GetNext() mut { if (n == null) return .Err; T r = n.v; n = n.nx; return r; } } }
class Program {
	static int32 sBad = 0;
	static void T(StringView n, bool ok) { if (ok) return; sBad++; Console.WriteLine("BAD {}", n); }
	static int Gcd(int a, int b) => b == 0 ? a : Gcd(b, a % b);
	static bool Find(List<int> l, int v, out int at) { for (int i < l.Count) { if (l[i] == v) { at = i; return true; } } at = -1; return false; }
	static int Nest(int n) { int r = 0; int Add(int k) { r += k; return k > 0 ? Add(k - 1) : r; } return Add(n); }
	static void Vary(params Object[] a) { String s = scope .(); for (let o in a) { if (o is int) s.Append("i"); else if (o is String) s.Append("s"); else if (o is float) s.Append("f"); else if (o == null) s.Append("n"); else s.Append("?"); } T("vary", s == "isfn?"); }
	static int32 Main() {
		let g = scope Grid(); g.At(1, 2).v = 200; g.At(1, 2).v += 100; g.At(0, 0).d = .S; g.c[1 * 3 + 1].on = true; g.At(2, 2).t.b = 1.5f; g.At(2, 2).t.a -= 3; T("grid", g.c[2 * 3 + 1].v == 44 && g.c[0 * 3 + 0].d == .S && g.Count(scope (c) => c.on) == 1 && g.c[2 * 3 + 2].t == (-3, 1.5f));
		Cell cc = g.c[2 * 3 + 2]; cc.t.a = 9; T("cellcp", g.c[2 * 3 + 2].t.a == -3);
		T("dir", Dir.Parse('E').Turn == .S && Dir.W.Turn == .N);
			T("opt2", Opt<int>().Or(7) == 7);
			let d = scope Der(); d.Run(); T("hook", d.x == 11);
			Base b = d; b.Prop = 4; T("prop", d.x == 8 && b.Prop == 2);
			b.Prop += 1; T("prop+", d.x == 6);
		let ll = scope LL<String>(); ll.Add("a"); ll.Add("b"); String js = scope .(); for (let s in ll) js.Append(s); T("ll", js == "ba");
		T("gcd", Gcd(48, 18) == 6);
		let li = scope List<int>() { 5, 6 }; T("find", Find(li, 6, let at) && at == 1 && !Find(li, 9, let a2) && a2 == -1);
		T("nest", Nest(4) == 10);
		Vary(1, "x", 2.0f, null, 'c');
		int x = 7; x = x++ + x; T("x++", x == 15);
		int y = 1; y += y += 2; T("y+=", y == 6 || y == 4);
		bool p = false; p = !p || (x = 0) == 0; T("sc", x == 15 && p);
		int z = -8; z >>= 1; z /= 3; z %= 2; T("cmp", z == -1);
		uint16 h = 0xABCD; T("bytes", (uint8)h == 0xCD && (uint8)(h >> 8) == 0xAB && (int8)(uint8)200 == -56);
		uint32 cnt = 2; int32 neg = -3; T("um", (int64)neg * cnt == -6);
		int64 tmo = cnt * neg; T("um2", tmo == -6);
		T("shl", (uint8)1 << 7 == 128);
		float f = 0.1f + 0.2f; T("ff", f == 0.3f || f > 0.3f);
		double dd = 0.1f; T("fd", dd != 0.1);
		T("int/", 5 / 2 * 2 == 4 && 5 % 2 == 1 && 5 / 2f == 2.5f);
		T("cast", (int)(2.999999999) == 2 && (uint32)3e9 == 3000000000);
		T("inf", 1 / 0.0 > 1e300 && -1 / 0.0 < -1e300);
		String m = scope .(); for (int i in 1...15) { if (i % 15 == 0) m.Append("FB"); else if (i % 5 == 0) m.Append("B"); else if (i % 3 == 0) m.Append("F"); else m.Append(i); } T("fizz", m == "12F4BF78FB11F1314FB");
		let wd = scope Dictionary<String, int>(); let w3 = scope String[](scope String("a"), scope String("b"), scope String("a")); for (let w in w3) { if (wd.TryGetValue(w, var c)) wd[w] = c + 1; else wd[w] = 1; } T("wc", wd["a"] == 2 && wd["b"] == 1 && wd.ContainsKey("b") && !wd.ContainsKey("c"));
		wd["a"]++; T("wd++", wd["a"] == 3);
		{ List<delegate int()> fs = scope .(); for (int i < 3) { int k = i * i; fs.Add(scope:: [=] () => k + i); } int t = 0; for (let q in fs) t = t * 10 + q(); T("clos", t == 26); }
		return sBad;
	}
}
