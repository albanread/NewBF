// N45: which overload a value is for, and what it becomes on the way there.
// expect: 42
using System;

delegate int D0();
delegate int D1(int a);
function int F0();
enum Mode { case A = 3; case B = 4; }
enum Pay { case None; case Num(int n); }
class Zed { }

class Made
{
	public int mN;
	public this(Mode? m) { mN = m == null ? 0 : (int)m.Value; }
	public this(int[] a) { mN = a.Count; }
	public this(D0 d, bool b) { mN = d(); }
	public this(Zed z, bool b) { mN = -1; }
	public this(Object o, StringView s) { let t = scope String(); o.ToString(t); mN = t == s ? 1 : -1; }
	public this(Zed z, StringView s) { mN = -2; }
}

class Program
{
	static char8 gC = 'q';
	static int M0() => 41;

	static int F(F0 f) => f();
	static int F(Zed z) => -1;
	static int D(D0 d) => d();
	static int D(Zed z) => -1;
	static int E(D1 d) => d(3);
	static int E(Zed z) => -1;
	static int S(int[3] a) => a[0] * 100 + a[1] * 10 + a[2];
	static int S(Zed z) => -1;
	static int C(float f) => (int)(f * 2);
	static int C(Zed z) => -1;
	static int N(int a, char8* t) => a * 10 + StringView(t).Length;
	static int N(float a, char8* t) => -(int)(a * 100) - StringView(t).Length;
	static int O(D0 p, int x) => p() + x;
	static int O(Zed p, int x) => -1;

	static int Main()
	{
		if (F(=> M0) != 41 || F(() => 7) != 7) return 1;
		if (D(scope () => 7) != 7 || D(scope => M0) != 41) return 2;
		if (E(scope (a) => a + 1) != 4) return 3;
		if (S((1, 2, 3)) != 123 || S(.(4, 5, 6)) != 456) return 4;
		int five = 5;
		if (C((.)five) != 10) return 5;

		// By name, in order and out of it.
		String st = scope .("st");
		if (N(a: 2, t: st) != 22 || N(t: st, a: 2) != 22) return 6;
		if (N(a: 1.5f, t: st) != -152 || N(t: st, a: 1.5f) != -152) return 7;
		if (N(t: $"a{1}b", a: 1) != 13) return 8;
		if (O(p: scope () => 7, x: 1) != 8 || O(x: 1, p: scope () => 7) != 8) return 9;
		if (O(p: scope => M0, x: 1) != 42 || O(x: 1, p: scope => M0) != 42) return 10;

		if (scope Made(.B).mN != 4 || scope Made(scope .(1, 2, 3)).mN != 3 || scope Made(scope .()).mN != 0) return 11;
		if (scope Made(scope () => 9, true).mN != 9) return 12;
		// A `char8` in an object is a `char8`.
		if (scope Made(gC, "q").mN != 1 || scope Made(Mode.B, "B").mN != 1) return 13;

		Object o = default(int);
		if (!(o is int) || (int)o != 0) return 14;
		return 42;
	}
}
