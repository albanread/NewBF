// expect: 0
// N37: what is evaluated, how often and when; operators; places in
// containers; `n += 2` of a `T?`; `a ??= b` evaluates `b` only when needed.
using System;
using System.Collections;
class F { public int v; public this(int x) { v = x; sN++; } public static int sN; }
struct V2 { public int x, y; public this(int a, int b) { x = a; y = b; } public static V2 operator-(V2 a) => .(-a.x, -a.y); public static implicit operator int(V2 a) => a.x; public static explicit operator V2(int a) => .(a, a); public int Len { get { return x + y; } } }
class Program {
	static int32 sBad = 0;
	static void T(StringView n, bool ok) { if (ok) return; sBad++; Console.WriteLine("BAD {}", n); }
	static int sC; static int C(int r) { sC++; return r; } static bool B(bool r) { sC++; return r; } static F Mk(int x) { sC++; return null; }
	static int Many(int a, params int[] r) { return a * 10 + r.Count; }
	static int Lp() { for (int i < 10) { defer { sC += 100; } if (i == 2) return i; } return -1; }
	static int Sw(int x) { switch (x) { case 0: return 10; case 1: fallthrough; case 2: return 12; case 3 when sC == 0: return 13; default: return 99; } }
	static int32 Main() {
		F a = scope F(1); F b = a; a ??= scope F(2); T("??= lazy", F.sN == 1 && a == b);
		F c = null; c ??= scope F(3); T("??= null", c.v == 3);
		F d = a ?? scope F(9); T("?? lazy", F.sN == 2 && d == a);
		sC = 0; bool q = B(false) && B(true); q = B(true) || B(false); T("sc", sC == 2 && q); int t = B(true) ? C(1) : C(2); T("tern", sC == 4 && t == 1);
		F n = null; int? ln = n?.v; T("?.", !ln.HasValue && (n?.v ?? 7) == 7 && (a?.v ?? 7) == 1);
		V2 v = .(1, 2); v = -v; T("neg", v.x == -1 && v.Len == -3);
		int vi = v; T("conv", vi == -1);
		v = (V2)5; T("conv2", v.y == 5);
		V2 w = v; w.x = 0; T("cp", v.x == 5);
		T("many", Many(1) == 10 && Many(1, 2, 3) == 12);
		sC = 0; T("lp", Lp() == 2 && sC == 300);
		sC = 0; T("sw", Sw(0) == 10 && Sw(1) == 12 && Sw(3) == 13 && Sw(4) == 99);
		sC = 1; T("sw when", Sw(3) == 99);
		int x = 0; x += C(1) + (x = 5); T("cmp assign", x == 11); int y = 3; y = y++ * 2 + y; T("incs", y == 10);
		let l = scope List<V2>(); l.Add(.(1, 1)); l.Add(.(2, 2)); l[0] = .(7, 8); l[1].x += 10; l[^1].y = 9; T("list", l[0].y == 8 && l[1].x == 12 && l[1].y == 9);
		l.Back = .(3, 3); T("back", l[1].x == 3);
		for (let i < l.Count) l[i].x *= 2; T("mul", l[0].x == 14);
		let ld = scope List<F>(); ld.Add(a); ld[0].v = 44; T("cls", a.v == 44);
		int[,] md = scope int[2, 3]; md[1, 2] = 4; md[1, 2]++; T("md", md[1, 2] == 5 && md[0, 2] == 0 && md.Count == 6);
		let dl = scope Dictionary<int, List<int>>(); dl[1] = scope List<int>(); dl[1].Add(5); dl[1].Add(6); T("dl", dl[1].Count == 2 && dl[1][1] == 6);
		dl[1][0] = 50; T("dl2", dl[1][0] == 50);
		let di = scope Dictionary<String, int>(); di["a"] = 1; di["a"] += 4; di["a"]++; T("di", di["a"] == 6 && di.Count == 1);
		V2* pv = &l[0]; pv.y = 77; T("pv", l[0].y == 77); ref V2 rv = ref l[1]; rv.x = 66; T("rv", l[1].x == 66); Span<V2> sp = l; sp[0].x = 1; T("sp", l[0].x == 1);
		int k = 10; { int kk = k; k = 3; T("in", kk == 10); } while (k-- > 0) { if (k == 1) break; } T("wh", k == 1);
		int cnt = 0; repeat { cnt++; } while (cnt < 3); T("rep", cnt == 3);
		float f = 7; f /= 2; T("f/", f == 3.5f);
		int i7 = 7; i7 /= 2; T("i/", i7 == 3);
		i7 = (int)(f * 2); T("f2i", i7 == 7);
		double dbl = 1e3; T("dbl", (int)dbl == 1000 && (float)dbl == 1000f);
		int mod = -7 % 3; T("mod", mod == -1);
		uint8 u8 = 250; u8 += 10; T("u8", u8 == 4);
		int8 i8 = 127; i8++; T("i8", i8 == -128);
		return sBad;
	}
}
