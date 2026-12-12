// expect: 0
// N37: initializers of another type than their field: `double r = 1;` stored
// the integer's bits (a static was 0), `int? n = 4` was null; `Prop++` in its
// own class.
using System;

enum E { A, B = 5, C }
class Inst
{
	public const int K = 7;
	public double r = 1;
	public float f = 3;
	public double n = -1;
	public double k = K;
	public double s = 1 + 2;
	public double half = 1 / 2;
	public double half2 = 1 / 2.0;
	public float q = K / 2;
	public int i = (int)'a';
	public E e = .C;
	public int? nn = 4;
	public double? dn = 2;
	public double[2] da = .(1, 2);
	public int64 sh = 1 << 40;
}
struct Val { public float x = 1, y = 2; public double z = 5; public this() { } }
class Stat
{
	public static double d = 1;
	public static float f = 2;
	public const double cd = 3;
	public const float cf = 4;
	public static int i = (int)2.9;
	public static double[3] a = .(1, 2, 3);
	public static double[] pa = new double[](1, 2) ~ delete _;
	public static int? sn = 8;
	public static readonly double ro = Inst.K;
}
class Cnt<T> { public int Count { get; private set; } public void P() { Count++; ++Count; Count += 2; Count--; } }

class Program
{
	static int32 sBad = 0;
	static void T(StringView n, bool ok) { if (ok) return; sBad++; Console.WriteLine("BAD {}", n); }
	static double D(double a = 1, float b = 2) => a + b;

	static int32 Main()
	{
		let a = scope Inst();
		T("fields", a.r == 1 && a.f == 3 && a.n == -1 && a.k == 7 && a.s == 3 && a.i == 97 && a.e == .C);
		T("quotients", a.half == 0 && a.half2 == 0.5 && a.q == 3);
		T("others", a.nn == 4 && a.dn == 2.0 && a.da[1] == 2 && a.sh == 1099511627776);
		Val v = .();
		T("struct", v.x == 1 && v.y == 2 && v.z == 5);
		T("statics", Stat.d == 1 && Stat.f == 2 && Stat.cd == 3 && Stat.cf == 4 && Stat.i == 2);
		T("statics 2", Stat.a[1] == 2 && Stat.pa[1] == 2 && Stat.sn == 8 && Stat.ro == 7);
		T("defaults", D() == 3 && D(4) == 6);
		let c = scope Cnt<int>();
		c.P();
		T("property", c.Count == 3);
		return sBad;
	}
}
