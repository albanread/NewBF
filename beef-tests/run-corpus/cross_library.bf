// expect: 0
// N37: constants from constants, a cache over a delegate, generic bases, places
// through `ref` getters, matrices, `<=>`, function values, NaN, recursion with
// defers.
using System;
using System.Collections;
static class K { public const int A = 3; public const int B = A * 2 + 1; public const float F = B / 2; public const String N = "kn"; public static int sN = B * 2; public static int[3] sArr = .(1, 2, 3); public static readonly int sR = sN + 1; }
class Cache<K1, V> where K1 : IHashable { Dictionary<K1, V> mD = new .() ~ delete _; public int miss; public V Get(K1 k, delegate V(K1) mk) { if (mD.TryGetValue(k, let v)) return v; miss++; V n = mk(k); mD[k] = n; return n; } }
class Bs<T> { public T v; public virtual T Get() => v; public static int sC; public this() { sC++; } }
class DvI : Bs<int> { public override int Get() => base.Get() + 1; }
class DvS : Bs<String> { public override String Get() => v == null ? "none" : v; }
struct Vec<T> { public T[4] d; public int n; public void Add(T x) mut { d[n++] = x; } public ref T this[int i] { get mut => ref d[i]; } public T At(int i) => d[i]; }
class Mat { float[9] m; public float this[int r, int c] { get => m[r * 3 + c]; set { m[r * 3 + c] = value; } } public static Mat Ident() { let a = new Mat(); for (int i < 3) a[i, i] = 1; return a; } public Mat Mul(Mat o) { let r = new Mat(); for (int i < 3) for (int j < 3) { float s = 0; for (int k < 3) s += this[i, k] * o[k, j]; r[i, j] = s; } return r; } }
struct Tm { public int32 h; public int32 m; public static int operator<=>(Tm a, Tm b) { int c = a.h <=> b.h; return c != 0 ? c : a.m <=> b.m; } }
class Program {
	static int32 sBad = 0;
	static void T(StringView n, bool ok) { if (ok) return; sBad++; Console.WriteLine("BAD {}", n); }
	static int Dbl(int x) => x * 2; static int Ap(function int(int) f, int v) => f(v); static int Ad(delegate int(int) f, int v) => f(f(v));
	static delegate int(int) Adder(int n) { return new (x) => x + n; }
	static mixin Inc(int x) { x++; x }
	static void Swp<A>(ref A a, ref A b) { A t = a; a = b; b = t; }
	static int Dep(int n, String s) { s.Append(n); defer s.Append('.'); if (n == 0) return 0; return 1 + Dep(n - 1, s); }
	static int Cnt(params int[] a) => a.Count; static int Tot(params Span<int> a) { int t = 0; for (int x in a) t += x; return t; }
	static bool Ev(int x) => x % 2 == 0;
	static int32 Main() {
		T("const", K.B == 7 && K.F == 3 && K.N == "kn" && K.sN == 14 && K.sR == 15 && K.sArr[2] == 3);
		K.sArr[1] += 5; T("sarr", K.sArr[1] == 7);
		let c = scope Cache<int, int>(); delegate int(int) sq = scope (x) => x * x; T("cache", c.Get(3, sq) == 9 && c.Get(3, sq) == 9 && c.Get(4, sq) == 16 && c.miss == 2);
		Bs<int> bi = scope DvI() { v = 4 }; Bs<String> bs = scope DvS(); T("gen", bi.Get() == 5 && bs.Get() == "none" && Bs<int>.sC == 1 && Bs<String>.sC == 1);
		bs.v = "q"; T("gen2", bs.Get() == "q");
		Object ob = bi; T("is", ob is DvI && (ob is Bs<int>) && !(ob is DvS) && (ob as DvS) == null && (ob as DvI).v == 4);
		Vec<float> v = .(); v.Add(1.5f); v.Add(2); v[0] += 1; T("vec", v.At(0) == 2.5f && v[1] == 2 && v.n == 2);
		var v2 = v; v2[0] = 0; T("vec2", v.At(0) == 2.5f);
		let m = Mat.Ident(); defer delete m; m[0, 2] = 4; let mm = m.Mul(m); T("mat", mm[0, 2] == 8 && mm[1, 1] == 1 && mm[2, 0] == 0);
		delete mm; Tm t1 = .() { h = 2, m = 5 }, t2 = .() { h = 2, m = 7 }; T("tm", t1 < t2 && t2 > t1 && t1 <= t1 && !(t1 >= t2));
		T("fn", Ap(=> Dbl, 4) == 8 && Ad(scope => Dbl, 3) == 12);
		let ad = Adder(5); T("ad", ad(2) == 7 && Ad(ad, 1) == 11);
		delete ad; int a = 1, b = 2; Swp(ref a, ref b); T("swp", a == 2 && b == 1);
		int[] sa = scope .(1, 2); Swp<int>(ref sa[0], ref sa[1]); T("swa", sa[0] == 2 && sa[1] == 1);
		String s = scope .(); T("dep", Dep(2, s) == 2 && s == "210...");
		T("prm", Cnt() == 0 && Cnt(1, 2, 3) == 3 && Tot(1, 2, 3) == 6);
		ref int ra = ref a; ra += 5; T("ref", a == 7);
		int* pa = &a; *pa *= 2; (*pa)++; T("ptr", a == 15 && ra == 15);
		T("sz", sizeof(Tm) == 8 && sizeof(int) == 8 && sizeof(char8) == 1);
		Span<int> sp = .(sa, 0, 2); sp[0] = 8; T("sp", sa[0] == 8 && sp.Length == 2);
		int tr = a > 10 ? a > 14 ? 3 : 2 : 1; T("tr", tr == 3);
		int k = 0; for (int i = 0, j = 10; i < j; i++, j--) k += j - i; T("for2", k == 30);
		repeat { k -= 7; } while (k > 0); T("rep", k == -5);
		{ int sh = 1; { sh++; } T("sh", sh == 2); } let (q, w) = (3, "w");
		T("dec", q == 3 && w == "w");
		Event<delegate void()> ev = default; int n = 0; delegate void() d1 = new [&] () => { n++; }; ev.Add(d1); ev(); ev(); T("ev", n == 2);
		ev.Dispose(); int[] e = scope int[0]; T("e0", e.Count == 0);
		HashSet<int> hs = scope .(); T("hs", hs.Add(1) && !hs.Add(1) && hs.Count == 1 && hs.Contains(1));
		double z0 = 0; double nan = z0 / z0; T("nan", nan != nan && !(nan == nan) && !(nan < 1) && !(nan > 1));
		T("math", Math.Max(2, 5) == 5 && Math.Abs(-3) == 3 && Math.Min(1.5f, 2) == 1.5f && Math.Sqrt(16) == 4 && Math.Clamp(9, 0, 5) == 5);
		return sBad;
	}
}
