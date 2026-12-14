// expect: 0
// N37: a generic stack that grows, chains of objects and `?.`, operators with
// conversions, a grid that calls a delegate, interfaces that inherit and are
// taken up again, order of evaluation, wrap-around of narrow numbers.
using System;
using System.Collections;
class St<T> where T : class { T[] mA = new T[2] ~ delete _; int mN; public void Push(T t) { if (mN == mA.Count) { let b = new T[mN * 2]; for (int i < mN) b[i] = mA[i]; delete mA; mA = b; } mA[mN++] = t; } public T Pop() { return mN == 0 ? null : mA[--mN]; } public int N { get { return mN; } } }
class Emp { public String name = new .() ~ delete _; public int age; public Emp boss; public this(StringView n, int a, Emp b = null) { name.Set(n); age = a; boss = b; } public int Chain => boss == null ? 0 : 1 + boss.Chain; }
struct Mny { public int64 c; public static Mny operator+(Mny a, Mny b) { Mny r; r.c = a.c + b.c; return r; } public static Mny operator-(Mny a) { Mny r; r.c = -a.c; return r; } public static bool operator<(Mny a, Mny b) => a.c < b.c; public static bool operator>(Mny a, Mny b) => a.c > b.c; public static Mny operator++(Mny a) { Mny r; r.c = a.c + 100; return r; } public static implicit operator Mny(int d) { Mny r; r.c = d * 100; return r; } }
class Grid<T> { T[] d; int w, h; public this(int x, int y) { w = x; h = y; d = new T[x * y]; } public ~this() { delete d; } public T this[int x, int y] { get { return d[y * w + x]; } set { d[y * w + x] = value; } } public int W => w; public delegate void(int, int, T) mOn ~ delete _; public void Each() { for (int y < h) for (int x < w) mOn(x, y, this[x, y]); } }
interface IFly { int Fly(); } interface ISwim { int Swim(); } interface IDuck : IFly, ISwim { int Quack() => Fly() + Swim(); }
class Duck : IDuck { public int f = 1; public int Fly() => f; public int Swim() => 20; } class Rub : Duck, IFly { public new int Fly() => 7; }
enum Dy { Mon = 1, Tue, Wed; public Dy Nx { get { switch (this) { case .Mon: return .Tue; case .Tue: return .Wed; case .Wed: return .Mon; } } } }
class Program {
	static int32 sBad = 0;
	static void T(StringView n, bool ok) { if (ok) return; sBad++; Console.WriteLine("BAD {}", n); }
	static int sLog; static int Lg(int d) { sLog = sLog * 10 + d; return d; }
	static int Fib(int n) { int a = 0, b = 1; for (int i < n) { let t = a + b; a = b; b = t; } return a; }
	static void Rev(int[] a) { int i = 0, j = a.Count - 1; while (i < j) { let t = a[i]; a[i++] = a[j]; a[j--] = t; } }
	static bool Pal(StringView s) { for (int i < s.Length / 2) if (s[i] != s[s.Length - 1 - i]) return false; return true; }
	static String Bin(uint32 v, String o) { if (v > 1) Bin(v >> 1, o); o.Append((v & 1) == 1 ? '1' : '0'); return o; }
	static void Fill<T>(Span<T> s, T v) { for (int i < s.Length) s[i] = v; }
	static mixin Mx(var a, var b) { a > b ? a : b }
	static int32 Main() {
		let st = scope St<String>(); for (int i < 5) st.Push(scope:: $"s{i}"); T("st", st.N == 5 && st.Pop() == "s4" && st.Pop() == "s3" && st.N == 3);
		let b = scope Emp("b", 50); let m = scope Emp("m", 40, b); let w = scope Emp("w", 30, m); T("emp", w.Chain == 2 && w.boss.boss.name == "b" && b.boss?.age == null && (w.boss?.age ?? 0) == 40);
		w.boss.age++; T("emp2", m.age == 41);
		Mny a = 3; a += 2; a++; T("mny", a.c == 600 && (-a).c == -600 && a > 5 && !(a < 5));
		Mny z = a++; T("mny2", z.c == 600 && a.c == 700);
		let g = scope Grid<int>(3, 2); g[2, 1] = 5; g[0, 0] -= 2; g[2, 1] += 1; int tot = 0; g.mOn = new [&] (x, y, v) => { tot += (x + y * 10) * v; }; g.Each(); T("grid", tot == 72 && g[0, 0] == -2);
		IDuck d = scope Duck(); T("duck", d.Quack() == 21 && d.Fly() == 1);
		IFly fl = d; T("fly", fl.Fly() == 1);
		Object od = d; T("oi", od is ISwim && (od as IFly) != null && !(od is Rub));
		Duck rb = scope Rub(); T("rub", rb.Fly() == 1);
		IFly rf = (Rub)rb; T("rub2", rf.Fly() == 7);
		Dy dy = .Wed; T("dy", dy.Nx == .Mon && dy.Nx.Nx == .Tue);
		int r = Lg(1) + Lg(2) * Lg(3); T("ord", r == 7 && sLog == 123);
		sLog = 0; int[] oa = scope int[4]; oa[Lg(1)] = Lg(2) + Lg(3); T("ord2", sLog == 123 && oa[1] == 5);
		bool sc = Lg(0) == 1 && Lg(9) == 9 || Lg(4) == 4; T("ord3", sc && sLog == 12304);
		T("fib", Fib(50) == 12586269025);
		int[] ra = scope .(1, 2, 3, 4, 5); Rev(ra); T("rev", ra[0] == 5 && ra[1] == 4 && ra[4] == 1);
		T("pal", Pal("abcba") && !Pal("abca") && Pal(""));
		T("bin", Bin(10, scope .()) == "1010");
		Fill(Span<int>(ra, 1, 2), 9); T("fill", ra[0] == 5 && ra[1] == 9 && ra[2] == 9 && ra[3] == 2);
		T("mx", Mx!(3, 4) == 4 && Mx!(2.5, 1.5) == 2.5);
		{ int x = 1; { int y = x; y++; x += y; } T("blk", x == 3); } var v = 5; v = v > 3 ? v - 3 : v + 3; T("v", v == 2);
		uint u = 5; u -= 6; T("u", u == uint.MaxValue);
		int8 q = -128; q = -q; T("neg8", q == -128);
		int16 h = 300; h *= 200; T("h", h == (int16)60000);
		uint8 sh = 0x81; sh >>= 1; T("sh", sh == 0x40);
		sh = (uint8)(sh << 2); T("sh2", sh == 0);
		int8 ss = -127; ss >>= 1; T("ss", ss == -64);
		uint8 no = 0x0F; T("not", (uint8)~no == 0xF0 && (no ^ 0xFF) == 0xF0);
		int64 big = 0x7FFFFFFFFFFFFFFF; big++; T("big", big < 0);
		T("cmpmix", (int64)(uint32)1 > (int32)-1 && (uint8)200 > 100 && (int8)-1 < (uint8)1);
		float f0 = 3; int i0 = 2; T("fi", f0 / i0 == 1.5f && i0 / f0 < 0.67f && (int)(f0 * i0) == 6);
		double dd = 1e15 + 0.5; T("dd", (int64)dd == 1000000000000000);
		T("chm", (char8)('a' + 1) == 'b' && 'z' - 'a' == 25 && (int)'0' == 48);
		char32 c32 = 'é'; T("c32", (uint32)c32 == 0xE9);
		String us = scope .(); us.Append(c32); T("utf", us.Length == 2 && us == "é");
		return sBad;
	}
}
