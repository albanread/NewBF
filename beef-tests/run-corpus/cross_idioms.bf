// expect: 0
// N37: what Beef programs write every day: `var a;`, `out var`, `..Call()`,
// mixins that return, `ref` locals, recursion, named tuples, patterns that bind.
using System;
using System.Collections;
enum Nd { case Num(int v); case Add(int a, int b); case Nil; }
class Bz { public int n; public Bz Ad(int k) { n += k; return this; } public int Z { get; set; } public this() { Z = 8; } public void Zi() { Z++; } public int this[int i] => i * n; protected int mP = 3; public int P => mP; }
class Dz : Bz { public int Q => mP + base.P; public Bz AsB() => (Bz)this; }
struct Sz { public int8 a; public int32 b; public int8 c; }
class Program {
	static int32 sBad = 0;
	static void T(StringView n, bool ok) { if (ok) return; sBad++; Console.WriteLine("BAD {}", n); }
	static int Mu(int a, int b) { var a; var b; a++; b += a; return a * 100 + b; }
	static int Nx(ref int a) { var a; a++; return a; }
	static void Two(out int a, out int b) { a = 1; b = 2; }
	static bool TryG(int k, out String v) { if (k == 1) { v = "one"; return true; } v = null; return false; }
	static mixin Guard(int x) { if (x < 0) return -1; }
	static int Gd(int x) { Guard!(x); return x * 2; }
	static mixin Twice(int x) { int r = x * 2; r }
	static int Ev(Nd n) { switch (n) { case .Num(let v) : return v; case .Add(var a, let b): a *= 2; return a + b; default: return -1; } }
	static int Sum(int n) => n <= 0 ? 0 : n + Sum(n - 1);
	static int Wh(int a) { int r = 0; loop: while (true) { switch (a) { case 0: break loop; case 1: r += 1; break; default: r += 10; } break; } return r; }
	static int32 Main() {
		T("mu", Mu(1, 2) == 204);
		int z = 5; T("nx", Nx(ref z) == 6 && z == 5);
		Two(var a1, var b1); a1 += b1; T("two", a1 == 3);
		Two(let _, let b2); T("disc", b2 == 2);
		T("try", TryG(1, let s1) && s1 == "one" && !TryG(2, let s2) && s2 == null);
		T("gd", Gd(-5) == -1 && Gd(4) == 8 && Twice!(4) + 1 == 9);
		T("ev", Ev(.Num(3)) == 3 && Ev(.Add(2, 3)) == 7 && Ev(.Nil) == -1);
		T("wh", Wh(0) == 0 && Wh(1) == 1 && Wh(2) == 10);
		let bz = scope Bz()..Ad(3)..Ad(4); T("casc", bz.n == 7 && bz[3] == 21);
		bz.Ad(1).Ad(1); T("chn", bz.n == 9 && bz.Z == 8);
		bz.Zi(); T("z", bz.Z == 9);
		let dz = scope Dz(); T("dz", dz.Q == 6 && dz.AsB() == dz && (dz.AsB() as Dz) === dz); _ = dz.Ad(2);
		T("us", dz.n == 2);
		String sb = scope String()..Append("ab")..Append("cd"); T(sb, sb == "abcd"); T("szs", sizeof(Sz) == 9 && strideof(Sz) == 12 && alignof(Sz) == 4);
		Object o = dz; if (let d2 = o as Dz) T("as", d2.n == 2);
		else T("as", false);
		if (o is Bz) { } else T("isb", false);
		Nd nd = .Add(1, 2); if (nd case .Add(let p, let q)) T("cs", p + q == 3);
		bool ic = nd case .Num; T("cs2", !ic);
		if (nd case .Add(1, let q2)) T("cs3", q2 == 2);
		else T("cs3", false);
		T("nm", nameof(Program) == "Program" && nameof(z) == "z");
		int bs = 0b1010; T("lit", bs == 10 && 1_000 == 1000 && 0xFF == 255 && 'a' == 97 && 1e3 == 1000.0);
		int[3] pb = .(); int* p0 = &pb[0]; p0[0] = 1; p0[1] = 2; *(p0 + 2) = 3; int* pe = p0 + 3; int sm = 0; while (p0 < pe) { sm += *p0; p0++; } T("ptr", sm == 6);
		int[,] gg = null; T("gg", gg == null);
		var lst = scope List<int>(); lst.Add(3); lst.Insert(0, 4); ref int fr = ref lst[0]; fr = 9; T("rl", lst[0] == 9 && lst.Back == 3 && lst.Front == 9);
		for (var i = 0; i < 3; i++) { if (i == 1) { continue; } lst.Add(i); } T("ls", lst.Count == 4 && lst[3] == 2 && lst.IndexOf(2) == 3 && lst.Contains(9));
		{ int i = 3; i = i++ + ++i; T("pp", i == 8);
		i = -i; T("neg", i == -8 && +i == -8); } T("sum", Sum(10) == 55);
		int sh = 1; sh <<= 3; sh |= 1; sh &= 0xF; sh ^= 2; T("shc", sh == 11);
		bool f1 = false; f1 |= true; f1 &= !f1; T("bc", !f1);
		(int, String) tt = (1, "x"); tt.1 = "y"; let (t0, t1) = tt; T("tt", t0 == 1 && t1 == "y");
		(int a, int b) nt = (a: 3, b: 4); T("nt", nt.a + nt.b == 7 && nt.0 == 3);
		delegate int(int) fa = null; fa = scope:: (x) => Sum(x); T("rec", fa(4) == 10);
		int cap = 1; delegate void() inc = scope [&] () => { cap *= 3; }; inc(); inc(); T("cap", cap == 9);
		function int(int) fp = => Sum; T("fp", fp(3) == 6);
		int x9 = 4; switch (x9) { case 1, 2, 3: T("sw", false);
		case 4: T("sw", true); }
		return sBad;
	}
}
