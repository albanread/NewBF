// expect: 0
// N37: a visitor over overloads in an interface, nullable structs, Results
// handed on, formats of every kind of value, order of evaluation, hashes in
// uint32, casts between numbers.
using System;
using System.Collections;
struct Pt { public int x, y; public this(int a, int b) { x = a; y = b; } public override void ToString(String s) { s.AppendF("({} {})", x, y); } }
enum Col { Red, Green = 5, Blue }
interface IVis { int Vis(Nm n); int Vis(Bin b); }
abstract class Ex { public abstract int Acc(IVis v); }
class Nm : Ex { public int n; public this(int a) { n = a; } public override int Acc(IVis v) => v.Vis(this); }
class Bin : Ex { public Ex l ~ delete _; public Ex r ~ delete _; public char8 op; public this(Ex a, char8 o, Ex b) { l = a; op = o; r = b; } public override int Acc(IVis v) => v.Vis(this); }
class Evl : IVis { public int nN; public int Vis(Nm n) { nN++; return n.n; } public int Vis(Bin b) { let x = b.l.Acc(this); let y = b.r.Acc(this); switch (b.op) { case '+': return x + y; case '*': return x * y; default: return 0; } } }
class Sv { protected int mX; public virtual int X { get => mX; set => mX = value; } public virtual void Set(int v) { X = v; } }
class Sw : Sv { public int nSet; public override int X { set { nSet++; base.X = value + 1; } } }
struct It { int n; int m; public this(int a) { n = 0; m = a; } public It GetEnumerator() => this; public Result<int> GetNext() mut { if (n >= m) return .Err; return n++; } }
class Program {
	static int32 sBad = 0;
	static void T(StringView n, bool ok) { if (ok) return; sBad++; Console.WriteLine("BAD {}", n); }
	static Pt? Find(List<Pt> l, int x) { for (let p in l) if (p.x == x) return p; return null; }
	static Result<int> Half(int x) { if (x % 2 != 0) return .Err; return x / 2; }
	static Result<int> Q(int x) { if (Half(x) case .Ok(let h)) return Half(h); return .Err; }
	static void Fmt(String s, Object o) { if (let i = o as int?) s.AppendF("i{}", i); else if (let p = o as String) s.AppendF("s{}", p); else s.AppendF("o{}", o); }
	static int Acc(delegate int(int, int) f, int[] a, int z) { int r = z; for (let x in a) r = f(r, x); return r; }
	static int32 sC; static int32 Nx() => ++sC;
	static int32 Main() {
		let e = scope Bin(new Bin(new Nm(2), '+', new Nm(3)), '*', new Nm(4)); let ev = scope Evl(); T("vis", e.Acc(ev) == 20 && ev.nN == 3);
		let sw = scope Sw(); Sv sv = sw; sv.X = 4; sv.Set(6); sv.X += 1; T("prop", sw.nSet == 3 && sv.X == 9);
		int tt = 0; for (let x in It(5)) tt += x; T("it", tt == 10);
		List<Pt> l = scope .() { Pt(1, 2), Pt(3, 4) }; T("find", Find(l, 3).Value.y == 4 && Find(l, 9) == null && !Find(l, 9).HasValue);
		Pt? np = Find(l, 1); T("np", np.HasValue && np.Value.x == 1);
		if (let f = Find(l, 3)) T("iflet", f.y == 4);
		else T("iflet", false);
		int? a = null, b = 3; T("lift", (a + b) == null && (b * 2) == 6 && !(a > b) && a != b);
		int d = a ?? b ?? 7; T("co", d == 3);
		T("try", Q(8).Value == 2 && (Q(6) case .Err) && (Half(3) case .Err));
		String s = scope .(); Fmt(s, "x"); Fmt(s, Pt(1, 2)); Fmt(s, Col.Blue); T(s, s == "sxo(1 2)oBlue"); s.Clear(); s.AppendF("{} {} {} {} {}", Col.Green, (Col)9, 'c', true, Pt(0, -1)); T(s, s == "Green 9 c true (0 -1)"); s.Clear(); s.AppendF("{0:X2}{1:x}|{2:0.00}|{3,6:0.0}|{4,-3}|", (uint8)10, 255, 1.005f, -2.25, 'z'); T(s, s == "0Aff|1.01|  -2.3|z  |" || s == "0Aff|1.00|  -2.3|z  |");
		T("acc", Acc(scope (x, y) => x * 10 + y, scope int[](1, 2, 3), 0) == 123);
		int[3] ar = .(Nx(), Nx(), Nx()); T("ord", ar[0] == 1 && ar[2] == 3);
		ar[Nx() - 4] = Nx(); T("ord2", ar[0] == 5 || ar[1] == 4);
		int ii = 0; ar[ii++] += 10; T("once", ii == 1 && ar[0] == 15);
		bool bb = (ii > 0) ^ (ii < 0); T("xor", bb);
		uint32 h = 2166136261; StringView hs = "abc"; for (int k < 3) { let c = hs[k]; h = (h ^ (uint32)c) * 16777619; } T("fnv", h == 0x1A47E90B);
		int64 q = 1; for (int i < 62) q *= 2; T("q", q == 0x4000000000000000 && q * 2 < 0);
		uint64 uq = (uint64)q * 2; T("uq", uq / 3 == 3074457345618258602 && uq % 10 == 8 && (double)uq > 9.2e18);
		int32 sg = -17; T("sg", sg / 5 == -3 && sg % 5 == -2 && sg >> 2 == -5 && (uint32)sg >> 28 == 15);
		float fa = 1e10f; T("f2i", (int)fa == 10000000000 && (int32)1.9f == 1 && (uint8)3.99 == 3);
		double acc = 0; for (int i < 10) acc += 0.1; T("acc", acc != 1.0 && Math.Abs(acc - 1) < 1e-9);
		Col c1 = .Red; c1 = (Col)((int)c1 + 5); T("col", c1 == .Green && c1 > .Red && c1 < .Blue);
		switch (c1) { case .Red, .Blue: T("sw", false);
		case .Green: T("sw", true); } String lit = "a\tb\x41\u{e9}\0"; T("lit", lit.Length == 7 || lit.Length == 6);
		T("raw", @"a\n".Length == 3 && "\\".Length == 1 && '\n' == (char8)10 && '\'' == (char8)39);
		return sBad;
	}
}
