// expect: 0
// N35: named arguments: overloads picked by the names, defaults left out in the
// middle, evaluation in the order written; methods and constructors.
using System;
struct P
{
	public int mX, mY;
	public this(int x, int y = 9) { mX = x; mY = y; }
}
class C
{
	public int mA;
	public this(int a, int b) { mA = a * 10 + b; }
	public virtual int Sub(int from, int take) { return from - take + mA; }
}
class Program
{
	static int sNext;
	static int Next() => ++sNext;
	static int F(int a, float b, int c) { return 10000 + a * 100 + (int)b * 10 + c; }
	static int F(int z, int a, float b) { return 20000 + z * 100 + a * 10 + (int)b; }
	static int F(int z = 1, int a = 2, double b = 3) { return 30000 + z * 100 + a * 10 + (int)b; }
	static int G(String s, int n = 1, String t = "t") { return s.Length() * 100 + n * 10 + t.Length(); }
	public static int32 Main()
	{
		if (F(1, 2, c: 3) != 10123) return 1;
		if (F(a: 1, 2, c: 3) != 10123) return 2;
		if (F(z: 1, 2, 3) != 20123) return 3;
		if (F(c: Next(), b: Next(), a: Next()) != 10321) return 4;
		if (F(a: 9) != 30193) return 5;
		if (G(t: "xyz", s: "ab") != 213) return 6;
		P p = .(y: 4, x: 3);
		if (p.mX != 3 || p.mY != 4) return 7;
		P q = P(x: 5);
		if (q.mX != 5 || q.mY != 9) return 8;
		C c = scope C(b: 2, a: 1);
		if (c.mA != 12) return 9;
		if (c.Sub(take: 1, from: 5) != 16) return 10;
		return 0;
	}
}
