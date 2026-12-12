// expect: 0
// N37: the order in which initializers, constructors, destructors, defers and
// `using` run (upstream: a class's field initializers, then its base's and the
// base's constructor, then its own); a tree through `Nd**`, lists in a
// dictionary.
using System;
using System.Collections;
static class L { public static String s = new String() ~ delete _; public static void A(StringView v) { s.Append(v); } public static bool Is(StringView v) { bool r = s == v; if (!r) Console.WriteLine("got {} want {}", s, v); s.Clear(); return r; } }
class P { public Q mQ = new Q("f") ~ { L.A("~f"); delete _; }; public this() { L.A("P"); } public virtual ~this() { L.A("~P"); } }
class Q { String n; public this(String a) { n = a; L.A("Q"); L.A(a); } public ~this() { L.A("~Q"); L.A(n); } }
class R : P { Q mR = new Q("r") ~ delete _; public this() : base() { L.A("R"); } public override ~this() { L.A("~R"); } }
struct Sc : IDisposable { String n; public this(String a) { n = a; L.A("+"); L.A(a); } public void Dispose() { L.A("-"); L.A(n); } }
enum Op : int32 { Add = 10, Sub, Mul = 20, Last; public bool IsAdd => this == .Add; public static Op From(int i) => (Op)i; }
enum Res { case Ok(String s, int n); case Bad(Op op); case Nest(Pt p); public int Score() { switch (this) { case .Ok(let s, let n): return s.Length * n; case .Bad(.Sub): return -1; case .Bad(let o): return (int)o; case .Nest(let p): return p.x; } } }
struct Pt { public int x, y; public this(int a, int b) { x = a; y = b; } public this(int a) : this(a, a) { y++; } public Pt With(int nx) { var r = this; r.x = nx; return r; } }
class Nd { public int k; public Nd l, r; public this(int a) { k = a; } public ~this() { delete l; delete r; } }
class Tree { Nd root ~ delete _; public int n; public bool Add(int k) { Nd* p = &root; while (*p != null) { if (k == (*p).k) return false; p = k < (*p).k ? &(*p).l : &(*p).r; } *p = new Nd(k); n++; return true; } public void Walk(delegate void(int) f) { Go(root, f); } void Go(Nd x, delegate void(int) f) { if (x == null) return; Go(x.l, f); f(x.k); Go(x.r, f); } public int Depth() { int D(Nd x) { if (x == null) return 0; return 1 + Math.Max(D(x.l), D(x.r)); } return D(root); } }
class Program {
	static int32 sBad = 0;
	static void T(StringView n, bool ok) { if (ok) return; sBad++; Console.WriteLine("BAD {}", n); }
	static int Early(int k) { let a = scope Q("a"); defer L.A("d"); if (k == 1) { let b = scope Q("b"); return 1; } for (int i < 2) { let c = scope Q("c"); if (i == 0) continue; if (k == 2) return 2; } L.A("e"); return 3; }
	static int32 Main() {
		{ let p = scope R(); } T("own", L.Is("QrQfPR~R~Qr~P~f~Qf"));
		{ P p = new R(); delete p; } L.s.Clear(); Early(1); T("e1", L.Is("QaQb~Qbd~Qa"));
		Early(2); T("e2", L.Is("QaQc~QcQc~Qcd~Qa"));
		Early(3); T("e3", L.Is("QaQc~QcQc~Qced~Qa"));
		using (Sc("x")) { L.A("in"); } T("us", L.Is("+xin-x"));
		{ using (let g = Sc("y")) { L.A("i"); } L.A("o"); } T("us2", L.Is("+yi-yo"));
		Op o = .Sub; T("en", (int)o == 11 && Op.Last == (Op)21 && !o.IsAdd && Op.From(10).IsAdd && o < .Mul);
		o++; T("en++", (int)o == 12);
		Res r = .Ok("abc", 4); T("r1", r.Score() == 12);
		r = .Bad(.Sub); T("r2", r.Score() == -1);
		r = .Bad(.Mul); T("r3", r.Score() == 20);
		r = .Nest(.(5)); T("r4", r.Score() == 5);
		if (r case .Nest(let p)) T("r5", p.y == 6 && p.With(1).x == 1 && p.x == 5);
		T("req", r == .Nest(.(5, 6)) && r != .Bad(.Add));
		let t = scope Tree(); int[6] ks = .(5, 2, 8, 1, 9, 2); for (let k in ks) t.Add(k); String s = scope .(); t.Walk(scope [&] (k) => { s.AppendF("{} ", k); }); T(s, s == "1 2 5 8 9 " && t.n == 5 && t.Depth() == 3);
		List<Pt> lp = scope .(); for (int i < 20) lp.Add(.(i)); for (int i < lp.Count) lp[i].x = 100; T("refl", lp[3].x == 100 && lp[3].y == 4);
		for (var p in lp) p.x = 0; T("cpl", lp[3].x == 100);
		int tot = 0; for (let p in lp) { if (p.y == 3) break; tot += p.y; } T("br", tot == 3);
		lp.Insert(1, .(7, 7)); T("ins", lp.Count == 21 && lp[1].x == 7 && lp[2].y == 2);
		lp.Clear(); T("clr", lp.Count == 0);
		Dictionary<String, List<int>> dl = scope .(); String[3] ws = .("a", "bb", "a"); for (let w in ws) { if (!dl.ContainsKey(w)) dl[w] = scope:: .(); dl[w].Add(w.Length); } T("dl", dl["a"].Count == 2 && dl["bb"][0] == 2);
		int sum = 0; for (let kv in dl) sum += kv.key.Length * kv.value.Count; T("kv", sum == 4);
		for (let (k, v) in dl) sum += v.Count; T("kv2", sum == 7);
		dl.Remove("a"); T("drm", dl.Count == 1 && !dl.ContainsKey("a"));
		return sBad;
	}
}
