// expect: 0
// N37: owned fields, abstract properties through interfaces, extension
// methods, operators, a `uint8` enum's members, nullable and string tests.
using System;
using System.Collections;
class Foo { public int a; public ~this() { Program.sD++; } }
class Own { public int[] mA = new int[3] ~ delete _; public List<Foo> mL = new .() ~ DeleteContainerAndItems!(_); public Foo mF ~ delete _; public Foo[] mFs; public ~this() { if (mFs != null) { for (let f in this.mFs) delete f; delete mFs; } } }
interface IHas { int Id { get; } String Name { get; } } abstract class Ab : IHas { public abstract int Id { get; } public virtual String Name => "ab"; public int Twice() => Id * 2; } class Im : Ab { int mI; public this(int i) { mI = i; } public override int Id => mI; } class Im2 : Im { public this() : base(5) {} public override String Name => "im2"; }
static class Ext { public static int Dbl(this int x) => x * 2; public static int Tot(this List<int> l) { int t = 0; for (let x in l) t += x; return t; } }
struct Vec { public float x, y; public this(float a, float b) { x = a; y = b; } public static Vec operator*(Vec a, float b) => .(a.x * b, a.y * b); public static Vec operator*(float b, Vec a) => a * b; public float Dot(Vec o) => x * o.x + y * o.y; public void Norm() mut { x = 1; y = 0; } public this() { this = default; } }
enum Col : uint8 { Red, Green = 5, Blue; public bool IsR => this == .Red; public static Col Def => .Blue; }
class Program {
	public static int sD;
	static int32 sBad = 0;
	static void T(StringView n, bool ok) { if (ok) return; sBad++; Console.WriteLine("BAD {}", n); }
	static T2 Pick<T1, T2>(T1 a, T2 b, bool c) where T1 : var { return b; }
	static int SumAll<T>(T[] a, delegate int(T) f) { int t = 0; for (let x in a) t += f(x); return t; }
	static int Nest(int n) { int Inner(int k) { if (k == 0) return 0; return k + Inner(k - 1); } return Inner(n); }
	static void Mod(Vec v, ref Vec w, Vec* p) { var v2 = v; v2.Norm(); w.Norm(); p.x = 9; }
	static mixin Max2(int a, int b) { a > b ? a : b }
	static int ForRet() { for (let i in 0..<5) { for (let j in 0..<5) { if (i * j == 6) return i * 10 + j; } } return -1; }
	static int32 Main() {
		{ let o = scope Own(); o.mL.Add(new Foo()); o.mL.Add(new Foo()); o.mF = new Foo(); o.mFs = new Foo[2]; o.mFs[0] = new Foo(); o.mFs[1] = new Foo(); o.mA[2] = 4; T("own", o.mA[2] == 4 && o.mA.Count == 3); } T("dt", sD == 5);
		IHas h = scope Im(7); T("abs", h.Id == 7 && h.Name == "ab" && ((Ab)h).Twice() == 14);
		h = scope Im2(); T("abs2", h.Id == 5 && h.Name == "im2");
		List<IHas> lh = scope .() { h, scope Im(2) }; int q = 0; for (let x in lh) q = q * 10 + x.Id; T("lh", q == 52);
		T("ext", 5.Dbl() == 10); let li = scope List<int>(); li.Add(4); li.Add(6); T("ext2", li.Tot() == 10); T("ext3", li.Count.Dbl() == 4);
		Vec v = .(1, 2); Vec w = 2 * v * 1.5f; T("vec", w.x == 3 && w.y == 6 && v.Dot(w) == 15);
		Vec pv = .(5, 5); Mod(v, ref w, &pv); T("mod", v.x == 1 && w.x == 1 && pv.x == 9);
		Vec z = .(); T("z", z.x == 0);
		Col c = .Green; T("col", (int)c == 5 && (int)Col.Def == 6 && !c.IsR && sizeof(Col) == 1);
		c++; T("col++", c == .Blue);
		c = (.)0; T("colr", c.IsR);
		switch (c) { case .Red: q = 1; default: q = 2; } T("colsw", q == 1);
		Object oc = Col.Green; T("ocol", oc is Col && (Col)oc == .Green);
		T("sumall", SumAll<String>(scope String[]("a", "bcd"), scope (s) => s.Length) == 4);
		T("nest", Nest(4) == 10);
		T("mix", Max2!(3, 8) == 8 && Max2!(9, 8) == 9);
		T("fr", ForRet() == 23);
		int? a = 3; int? b = null; T("nul", (a + b) == null && (a + 1) == 4 && a.Value == 3 && !(a < b) && (b ?? 6) == 6);
		if (a.HasValue && a.Value > 2) q = 77; T("nv", q == 77);
		Vec? nvv = v; nvv = null; T("nvv", nvv == null && !nvv.HasValue);
		String s = scope .("Hello"); T("str", s.Contains('l') && s.IndexOf('l') == 2 && s.EndsWith("lo") && s.Substring(1, 3) == "ell");
		String e = null; T("sn", e == null && s != e);
		s.Clear(); T("emp", s.IsEmpty && s == "");
		s.Append(3.5f); s.Append(true); T("ap", s == "3.5True" || s == "3.5true");
		let t2 = (a: 1, b: "x"); T("tn", t2.a == 1 && t2.b == "x");
		delegate int(int) fact = null; fact = scope [&] (n) => n <= 1 ? 1 : n * fact(n - 1); T("rec dl", fact(5) == 120);
		uint8[4] bytes = .(1, 2, 3, 4); int32 asI = *(int32*)&bytes; T("cast", asI == 0x04030201);
		int sum = 0; for (let bb in bytes) sum += bb; T("bsum", sum == 10);
		int32 neg = -5; T("ucast", (uint8)neg == 251 && (uint32)neg == 4294967291 && (int64)(uint32)neg == 4294967291 && (int)neg == -5);
		T("sh", (neg >> 1) == -3 && ((uint32)neg >> 28) == 15);
		T("f", (int)-2.7f == -2 && (uint8)3.9 == 3);
		T("chc", (int)'A' == 65 && (char8)('A' + 2) == 'C');
		return sBad;
	}
}
