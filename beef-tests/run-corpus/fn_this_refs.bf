// expect: 0
// N35: `function R(C this, …)` values: assignment, `(.)=> C.M`, the override an
// object has, `mut this`, `=> T.M` and the checks that the types of `this` fit.
using System;
class A
{
	public int mA = 100;
	public int Get(int x) { return mA + x; }
	public virtual int V(int x) { return mA + x + 1000; }
	public int Gen<T>(T x) where T : var { return mA + (int)x; }
}
class B : A
{
	public override int V(int x) { return mA + x + 2000; }
	public int OnlyB(int x) { return mA + x + 3000; }
	public int Own(B o) { function int(B this, int x) f = => V; return f(o, 1); }
}
struct S
{
	public int mN = 5;
	public int Peek(int x) { return mN + x; }
	public void Bump(int x) mut { mN += x; }
}
interface IRun { static int Run(); }
class R1 : IRun { public static int Run() { return 41; } }
class Holder<T> where T : IRun
{
	static function int() sF = => T.Run;
	public static int Go() { return sF(); }
}
static class Util { public static int Twice<T>(T v) where T : var { return (int)v * 2; } }
class Program
{
	static int Use<T>(T target, function int(T this, int x) f) where T : class { return f(target, 1); }
	public static int32 Main()
	{
		A a = scope A();
		B b = scope B();
		A ab = b;
		function int(A this, int x) f = => a.Get;
		if (f(a, 1) != 101) return 1;
		f = => A.V;
		if (f(a, 1) != 1101) return 2;
		if (f(b, 1) != 1101) return 3;
		f = => ab.V;
		if (f(a, 1) != 2101) return 4;
		f = => a.V;
		if (f(b, 1) != 1101) return 5;
		f = => a.Gen<int>;
		if (f(a, 4) != 104) return 6;
		f = (.)=> B.OnlyB;
		if (f(b, 1) != 3101) return 7;
		f = (function int(A this, int x))=> B.OnlyB;
		if (f(b, 2) != 3102) return 8;
		if (b.Own(b) != 2101) return 9;
		if (Use(b, => A.Get) != 101 || Use(b, f) != 3101) return 10;

		function int(S this, int x) g = => S.Peek;
		function void(mut S this, int x) h = => S.Bump;
		S s = .();
		h(s, 10);
		if (g(s, 1) != 16) return 11;
		if (Holder<R1>.Go() != 41) return 12;
		function int(int v) tw = => Util.Twice<int>;
		if (tw(21) != 42) return 13;

		function int(B this, int x) fb = f;
		bool bad = [IgnoreErrors(true)] { f = => B.OnlyB; true };
		if (bad) return 14;
		bad = [IgnoreErrors(true)] { f = fb; true };
		if (bad) return 15;
		bad = [IgnoreErrors(true)] { g = (.)=> A.Get; true };
		if (bad) return 16;
		bad = [IgnoreErrors(true)] { Use(a, => B.OnlyB); true };
		if (bad) return 17;
		return 0;
	}
}
