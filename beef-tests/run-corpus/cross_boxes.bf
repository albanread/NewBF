// expect: 0
// N37: generics over interfaces by `ref`, boxes, delegates over generic
// structs, captures, shifts.
using System;
using System.Collections;
interface IInc { void Inc() mut; int Val { get; } }
struct Ci : IInc { public int n; public void Inc() mut { n++; } public int Val => n; }
class Cc : IInc { public int n; public void Inc() { n += 10; } public int Val => n; }
struct Gen<T> { public T a; public T b; public this(T x, T y) { a = x; b = y; } public void Swap() mut { T t = a; a = b; b = t; } public Gen<U> Conv<U>(delegate U(T) f) { return Gen<U>(f(a), f(b)); } }
class Ev<T> { List<delegate void(T)> mL = new .() ~ DeleteContainerAndItems!(_); public void On(delegate void(T) d) { mL.Add(d); } public void Fire(T v) { for (let d in mL) d(v); } }
class Cache<K, V> where K : IHashable { Dictionary<K, V> mD = new .() ~ delete _; public int mMiss; public V Get(K k, delegate V(K) mk) { if (mD.TryGetValue(k, let v)) return v; mMiss++; let n = mk(k); mD[k] = n; return n; } }
enum Tree { case Leaf(int v); case Pair(int a, int b); }
class Bs { protected int mP = 1; public int P { get { return mP; } protected set { mP = value; } } public virtual void Set(int x) { P = x; } } class Ds : Bs { public override void Set(int x) { base.Set(x + 1); P *= 2; } }
class Program {
	static int32 sBad = 0;
	static void T(StringView n, bool ok) { if (ok) return; sBad++; Console.WriteLine("BAD {}", n); }
	static void Twice<T>(ref T x) where T : IInc { x.Inc(); x.Inc(); }
	static void ByVal<T>(T x) where T : IInc { var y = x; y.Inc(); }
	static void Via(IInc i) { i.Inc(); }
	static int Cnt<T>(List<T> l, delegate bool(T) p) { int n = 0; for (let x in l) if (p(x)) n++; return n; }
	static T Red<T>(Span<T> s, T z, delegate T(T, T) f) { T a = z; for (let x in s) a = f(a, x); return a; }
	static bool Eq<T>(T a, T b) { return a == b; }
	static int Tree1(Tree t) { if (t case .Leaf(let v)) return v; if (t case .Pair(let a, let b) && a > b) return a - b; return -1; }
	static int32 Main() {
		Ci s = .(); Twice(ref s); T("twice", s.n == 2);
		ByVal(s); T("byval", s.n == 2);
		Via(s); T("via box", s.n == 2);
		Cc c = scope Cc(); Twice(ref c); T("twc", c.n == 20);
		ByVal(c); Via(c); T("cls", c.n == 40);
		IInc bx = s; bx.Inc(); bx.Inc(); T("box", bx.Val == 4 && s.n == 2);
		Gen<int> g = .(1, 2); g.Swap(); T("swap", g.a == 2 && g.b == 1);
		let h = g.Conv<String>(scope (x) => (x == 2) ? "two" : "one"); T("conv", h.a == "two" && h.b == "one");
		let hf = g.Conv<float>(scope (x) => x / 2.0f); T("convf", hf.a == 1 && hf.b == 0.5f);
		{ let e = scope Ev<Gen<int>>(); int tot = 0; e.On(new [&] (v) => { tot += v.a; }); e.On(new [&] (v) => { tot += v.b * 100; }); e.Fire(g); T("ev", tot == 102); }
		{ let ca = scope Cache<int, Gen<int>>(); for (int i in 0..<6) { let r = ca.Get(i % 2, scope (k) => Gen<int>(k, k * k + 5)); T("cache", r.b == (i % 2 == 0 ? 5 : 6)); } T("miss", ca.mMiss == 2); }
		let l = scope List<Gen<int>>(); for (int i < 5) l.Add(.(i, 5 - i)); int lim = 2; T("cnt", Cnt<Gen<int>>(l, scope [&] (x) => x.a > lim) == 2);
		for (let i < l.Count) l[i].Swap(); T("swl", l[0].a == 5 && l[4].a == 1);
		T("cnt2", Cnt<Gen<int>>(l, scope (x) => x.a >= 4) == 2);
		int[] ar = scope int[](3, 1, 2); T("red", Red<int>(ar, 100, scope (a, b) => a - b) == 94);
		T("eq", Eq("a", "a") && Eq(1.5, 1.5) && !Eq(1, 2));
		String sa = scope .("q"); String sb = scope .("q"); T("eqs", Eq(sa, sb));
		T("tree", Tree1(.Leaf(4)) == 4 && Tree1(.Pair(5, 3)) == 2 && Tree1(.Pair(1, 3)) == -1);
		let d = scope Ds(); d.Set(4); T("prot", d.P == 10); Bs b = d; b.Set(0); T("prot2", b.P == 2);
		delegate int() fs0 = null; { int[3] vs = .(5, 6, 7); int k = 1; fs0 = scope:: [=] () => vs[k]; k = 2; vs[1] = 99; } T("cap val", fs0() == 6);
		delegate void() db = scope => c.Inc; db(); T("bound", c.n == 50); function int(int, int) fp = (a, b) => a * 10 + b; T("fp", fp(1, 2) == 12);
		var lst = scope List<int>(); for (int i = 0; i < 20; i++) lst.Add(i * i); lst.RemoveAt(3); lst.Insert(1, 77); T("lst", lst.Count == 20 && lst[1] == 77 && lst[4] == 16 && lst.IndexOf(16) == 4 && lst.Contains(361));
		lst.Clear(); T("clr", lst.Count == 0);
		int i2 = 0; int b2 = 10; for (int a = 0; a < b2; a++, b2--) i2++; T("for2", i2 == 5);
		int x = 5; { int y = x; x = y + 1; { x *= 2; } } T("scp", x == 12);
		bool bb = x > 3 == true; T("bb", bb);
		int tern = x > 5 ? x < 10 ? 1 : 2 : 3; T("tern", tern == 2);
		uint8 u = 200; u >>= 1; T("u>>", u == 100);
		int8 sg = -100; sg >>= 1; T("s>>", sg == -50);
		int64 bits = 1; bits <<= 40; T("<<", bits == 0x10000000000);
		uint32 rot = 0x80000001; rot = (rot << 1) | (rot >> 31); T("rot", rot == 3);
		T("not", (uint8)~(uint8)1 == 254 && ~(uint32)0 == 0xFFFFFFFF);
		return sBad;
	}
}
