// expect: 0
// N37: `var n;` of a parameter is a copy to change (it was a new, unset local),
// `C(1.5)` is the generic `C<T>` beside `C(int)` (it was cut to 1), unions,
// pools, primes, CRC-32 and xorshift in unsigned arithmetic.
using System;
using System.Collections;
struct Bs { public int a = 1; public int Sum() => a; public void Inc() mut { a++; } }
struct Dv : Bs { public int b = 2; public int All() => Sum() + b; }
[Union] struct Un { public uint32 u; public float f; public uint8[4] b; }
struct Sm<T> { public T x; public T y; public static Sm<T> Of(T a, T b) { Sm<T> s; s.x = a; s.y = b; return s; } public bool Same => x == y; public static bool operator==(Sm<T> a, Sm<T> b) => a.x == b.x && a.y == b.y; }
class Pool<T> where T : class, new, delete { List<T> mF = new .() ~ DeleteContainerAndItems!(_); public int made; public T Get() { if (mF.Count > 0) { T t = mF[mF.Count - 1]; mF.RemoveAt(mF.Count - 1); return t; } made++; return new T(); } public void Put(T t) { mF.Add(t); } }
class Bl { public int hits; }
class Mach { public enum St { Idle, Run, Done } public St s; public int t; public bool Step() { switch (s) { case .Idle: s = .Run; return true; case .Run: if (++t == 3) s = .Done; return true; case .Done: return false; } } }
class Nt { public delegate int(int) f ~ delete _; public Nt nx ~ delete _; public int Run(int x) { int r = f(x); if (nx != null) return nx.Run(r); return r; } }
static class G { public static int C<T>(T t) => 1; public static int C(int t) => 2; public static int C(String t) => 3; public static int N<T>() => sizeof(T); public static T Def<T>() => default; public static bool IsN<T>(T v) where T : class => v == null; }
class Program {
	static int32 sBad = 0;
	static void T(StringView n, bool ok) { if (ok) return; sBad++; Console.WriteLine("BAD {}", n); }
	static int Cp(Dv d) { var d2 = d; d2.a = 50; return d2.All(); }
	static (int lo, int hi) MM(int[] a) { int l = a[0], h = a[0]; for (int x in a) { if (x < l) l = x; if (x > h) h = x; } return (l, h); }
	static int Dig(int n) { int s = 0; var n; while (n > 0) { s += n % 10; n /= 10; } return s; }
	static bool Prime(int n) { if (n < 2) return false; for (int i = 2; i * i <= n; i++) if (n % i == 0) return false; return true; }
	static int Col(int n) { int c = 0; var v = n; while (v != 1) { v = v % 2 == 0 ? v / 2 : v * 3 + 1; c++; } return c; }
	static uint32 Crc(StringView s) { uint32 c = 0xFFFFFFFF; for (int i < s.Length) { c ^= (uint8)s[i]; for (int k < 8) c = (c & 1) != 0 ? (c >> 1) ^ 0xEDB88320 : c >> 1; } return ~c; }
	static uint64 Rnd(ref uint64 s) { s ^= s << 13; s ^= s >> 7; s ^= s << 17; return s; }
	static int32 Main() {
		Dv d = .(); d.Inc(); T("dv", d.All() == 4 && Cp(d) == 52 && d.a == 2);
		Un un = default; un.f = 1.0f; T("un", un.u == 0x3F800000 && un.b[3] == 0x3F && sizeof(Un) == 4);
		let s1 = Sm<int8>.Of(3, 3); T("sm", s1.Same && s1 == Sm<int8>.Of(3, 3) && !(s1 == Sm<int8>.Of(3, 4)));
		let pl = scope Pool<Bl>(); let b1 = pl.Get(); b1.hits = 4; pl.Put(b1); let b2 = pl.Get(); T("pool", b2 == b1 && b2.hits == 4 && pl.made == 1);
		pl.Put(b2);
		let m = scope Mach(); int n = 0; while (m.Step()) n++; T("mach", n == 4 && m.s == .Done && m.t == 3);
		Nt c = scope Nt(); c.f = new (x) => x + 1; c.nx = new Nt(); int k = 10; c.nx.f = new [=k] (x) => x * k; k = 0; T("chain", c.Run(2) == 30);
		T("ov", G.C(1) == 2 && G.C("a") == 3 && G.C(1.5) == 1 && G.N<int16>() == 2 && G.Def<int>() == 0 && G.Def<String>() == null && G.IsN<String>(null));
		let mm = MM(scope int[](4, -2, 9)); T("mm", mm.lo == -2 && mm.hi == 9);
		(let lo, let hi) = MM(scope int[](1)); T("mm2", lo == hi);
		T("dig", Dig(98765) == 35);
		int pc = 0; for (int i < 100) if (Prime(i)) pc++; T("pr", pc == 25);
		T("col", Col(27) == 111);
		T("crc", Crc("123456789") == 0xCBF43926);
		uint64 sd = 88172645463325252; T("xs", Rnd(ref sd) == 8748534153485358512 && Rnd(ref sd) == 3040900993826735515);
		String st = scope .(); for (int i = 1; i <= 3; i++) { for (int j = 1; j <= i; j++) { st.AppendF("{}", i * j); if (j < i) st.Append(','); } st.Append(';'); } T(st, st == "1;2,4;3,6,9;"); int w = 10; while (w-- > 0) { if (w % 3 == 0) continue; if (w < 4) break; } T("wl", w == 2);
		int8[4] sb = .(-1, 2, -3, 4); int ss = 0; for (let x in sb) ss += x; T("sb", ss == 2);
		uint8 um = (uint8)sb[0]; T("um", um == 255 && (int)um + sb[0] == 254);
		float[2] v = .(1, 2); float[2] vv = v; vv[0] = 9; T("fl", v[0] == 1 && vv[0] + v[1] == 11);
		double avg = (double)(1 + 2) / 2; T("avg", avg == 1.5);
		int q = (int)Math.Round(2.6) + (int)(-2.6); T("q", q == 1);
		T("tern", (k == 0 ? "z" : "n") == "z");
		bool? tb = null; T("tb", tb != true && !(tb ?? false));
		tb = false; T("tb2", tb == false && tb.HasValue);
		return sBad;
	}
}
