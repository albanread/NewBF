// expect: 0
// N37: constructor chains with defaults, `new` methods beside virtual ones,
// indexers, enumerators, operators, a parser, places used once.
using System;
using System.Collections;
class Animal { public String mName; public int legs = 4; public this(String n, int l = 4) { mName = n; legs = l; } public virtual void Say(String o) { o.Append("?"); } public virtual int Cost(int n) => n; }
class Dog : Animal { public int age = 2; public this() : base("dog") { age++; } public this(int a) : this() { age += a; } public override void Say(String o) { base.Say(o); o.Append("woof"); } public override int Cost(int n) => base.Cost(n) * 2; }
class Bird : Animal { public this() : base("bird", 2) { } public new int Cost(int n) => -1; }
class Matrix { float[] d; public int W { get; } public int H { get; } public this(int w, int h) { W = w; H = h; d = new float[w * h]; } public ~this() { delete d; } public float this[int x, int y] { get { return d[y * W + x]; } set { d[y * W + x] = value; } } }
struct Iter : IEnumerator<int> { int i; int n; public this(int k) { i = 0; n = k; } public Result<int> GetNext() mut { if (i >= n) return .Err; return i++ * 10; } }
class Coll { public Iter GetEnumerator() => Iter(3); }
struct Money { public int c; public this(int v) { c = v; } public static implicit operator Money(int v) => .(v); public static explicit operator int(Money m) => m.c; public static Money operator-(Money a, Money b) => .(a.c - b.c); public static Money operator++(Money a) => .(a.c + 1); public static bool operator<(Money a, Money b) => a.c < b.c; public static bool operator>(Money a, Money b) => a.c > b.c; }
enum Tok { case Num(double v); case Op(char8 c); case End; }
class Parser { String s; int p; public this(String t) { s = t; } Tok Next() { while (p < s.Length && s[p] == ' ') p++; if (p >= s.Length) return .End; char8 c = s[p]; if (c.IsDigit) { double v = 0; while (p < s.Length && s[p].IsDigit) { v = v * 10 + (s[p] - '0'); p++; } return .Num(v); } p++; return .Op(c); }
	Tok cur; void Adv() { cur = Next(); } public double Parse() { Adv(); return Expr(); } double Expr() { double a = Term(); while (true) { if (cur case .Op('+')) { Adv(); a += Term(); } else if (cur case .Op('-')) { Adv(); a -= Term(); } else return a; } } double Term() { double a = Fac(); while (true) { switch (cur) { case .Op('*'): Adv(); a *= Fac(); case .Op('/'): Adv(); a /= Fac(); default: return a; } } } double Fac() { if (cur case .Num(let v)) { Adv(); return v; } if (cur case .Op('-')) { Adv(); return -Fac(); } if (cur case .Op('(')) { Adv(); double r = Expr(); Adv(); return r; } return 0; } }
class Program {
	static int32 sBad = 0;
	static void T(StringView n, bool ok) { if (ok) return; sBad++; Console.WriteLine("BAD {}", n); }
	static int sCalls; static int Side(int v) { sCalls++; return v; }
	static Result<int, String> Div(int a, int b) { if (b == 0) return .Err("div0"); return .Ok(a / b); }
	static Result<int> Chain(int a, int b) { let r = Div(a, b); if (r case .Err) return .Err; return r.Value + 1; }
	static void Fill(int[] a, int v) { for (int i < a.Count) a[i] = v * i; } static void Ren(ref String s) { s = "new"; } static void App(String s) { s.Append("+"); } static int[] Mk(int n) { let r = new int[n]; Fill(r, 3); return r; }
	static int Def(int a, int b = 2 * 3, String s = "d", bool q = false) => a + b + s.Length + (q ? 100 : 0);
	static T Max<T>(T a, T b) where T : IOpComparable => a < b ? b : a;
	static int32 Main() {
		let d = scope Dog(5); T("ctor", d.age == 8 && d.legs == 4 && d.mName == "dog");
		Animal a = d; String o = scope .(); a.Say(o); T("say", o == "?woof" && a.Cost(3) == 6);
		Animal bi = scope Bird(); T("new", bi.Cost(3) == 3 && ((Bird)bi).Cost(3) == -1 && bi.legs == 2);
		T("is", a is Dog && !(bi is Dog) && (bi as Dog) == null && a is Animal);
		if (let dg = a as Dog) T("aslet", dg.age == 8);
		let m = scope Matrix(3, 2); m[2, 1] = 5; m[0, 0] += 2; m[2, 1] *= 2; T("mat", m[2, 1] == 10 && m[0, 0] == 2 && m[1, 1] == 0);
		int s = 0; for (let x in scope Coll()) s += x; T("enum", s == 30);
		for (let x in Iter(4)) s += x; T("enum2", s == 90);
		Money mo = 5; mo = mo - 2; mo++; T("money", (int)mo == 4 && mo < 5 && mo > .(3));
		T("parse", scope Parser("1 + 2 * (3 - 4) / 2 - -5").Parse() == 5); T("parse2", scope Parser("12*12-100/8").Parse() == 131.5);
		T("res", Div(7, 2) case .Ok(3));
		if (Div(1, 0) case .Err(let er)) T("err", er == "div0");
		T("chain", Chain(9, 3).Value == 4 && Chain(1, 0) case .Err);
		int got = 0; switch (Div(8, 2)) { case .Ok(let v): got = v; case .Err: got = -1; } T("sw", got == 4);
		int[] ar = Mk(4); defer delete ar; T("mk", ar[3] == 9 && ar.Count == 4);
		String z = "old"; Ren(ref z); T("ren", z == "new");
		String z2 = scope .("a"); App(z2); T("app", z2 == "a+");
		T("def", Def(1) == 8 && Def(1, 1) == 3 && Def(1, q: true) == 108 && Def(1, s: "abc") == 10);
		sCalls = 0; int[4] fa = default; fa[Side(1)] += 5; fa[Side(2)]++; T("once", sCalls == 2 && fa[1] == 5 && fa[2] == 1);
		ar[Side(0)] += Side(4); T("once2", sCalls == 4 && ar[0] == 4);
		let dc = scope Dictionary<int, int>(); dc[Side(3)] = 1; dc[Side(3)] += 1; T("once3", sCalls == 6 && dc[3] == 2);
		int i = 0; i = i++ + ++i; T("i++", i == 2);
		int j = 5; j -= j++ - 2; T("j", j == 3);
		int k = 2; k <<= k + 1; T("k", k == 16);
		T("maxd", Math.Max(2, 7) == 7 && Math.Min(-1, 1) == -1 && Math.Sqrt(16) == 4 && Math.Clamp(9, 0, 5) == 5 && Math.Floor(-1.5) == -2 && Math.Round(2.6) == 3);
		char8[4] cb = .('a', 'b', 'c', 0); String cs = scope .(&cb); T("cstr", cs == "abc");
		uint8* up = (uint8*)&cb; T("up", up[1] == 98 && *(up + 2) == 99);
		int32 bits = 0x3f800000; T("punch", *(float*)&bits == 1.0f);
		int* ip = &i; *ip = 9; T("ip", i == 9);
		(*ip)++; T("ip2", i == 10);
		uint32 a32 = 0xFFFFFFFF; uint64 b64 = a32 + 1; T("u32+1", b64 == 0 || b64 == 0x100000000);
		int32 q32 = 100000; int64 r64 = (int64)q32 * q32; T("wide", r64 == 10000000000);
		uint8 bb = 0x0F; bb = (uint8)(bb << 4 | bb >> 4); T("nib", bb == 0xF0);
		bool t3 = 1 < 2 == 2 < 3; T("prec", t3);
		T("char", 'a' + 1 == 'b' && (char8)('a' + 2) == 'c' && 'z' - 'a' == 25);
		T("tern", (true ? 1 : 2.5) == 1.0);
		let lq = scope List<int>() { 4, 8, 15, 16 }; for (int it < lq.Count) lq[it] *= 2; T("refl", lq[0] == 8 && lq[3] == 32);
		int sm = 0; for (let it in lq) { if (it == 16) continue; if (it == 32) break; sm += it; } T("sm", sm == 38);
		lq.RemoveAt(2); T("lr", lq.Count == 3 && lq.IndexOf(32) == 2);
		lq[lq.Count - 1] = 1; T("lz", lq.Back == 1);
		return sBad;
	}
}
