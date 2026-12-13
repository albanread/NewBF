// expect: 42
// N41: overloads that differ in the type of a delegate or `function` alone:
// the one that the lambda, the method or the variable fits is called.
using System;
delegate int NoArgs();
delegate int OfObject(Object o);
delegate int OfInt(int a);
delegate int OfTwo(int a, int b);

class C
{
	public int mKind;
	public this(NoArgs d) { mKind = 100 + d(); delete d; }
	public this(OfObject d) { mKind = 200 + d(null); delete d; }
	public this(OfTwo d) { mKind = 300 + d(1, 2); delete d; }
	public this(NoArgs d, int x) { mKind = 400 + d() + x; delete d; }
	public this(OfInt d, int x) { mKind = 500 + d(1) + x; delete d; }
	public this(function int(float f) g) { mKind = 600 + g(2.5f); }

	public static int F(NoArgs d) { defer delete d; return 100 + d(); }
	public static int F(OfObject d) { defer delete d; return 200 + d(null); }
	public static int F(OfInt d) { defer delete d; return 300 + d(7); }
	public int G(OfTwo d) { defer delete d; return 100 + d(1, 2); }
	public int G(NoArgs d) { defer delete d; return 200 + d(); }
	public virtual int V(NoArgs d) { defer delete d; return 100 + d(); }
	public virtual int V(OfInt d) { defer delete d; return 200 + d(5); }
}

class D : C
{
	public this() : base(new (a, b) => a * 10 + b) { }
	public override int V(OfInt d) { defer delete d; return 300 + d(6); }
}

class Program
{
	static int R0() { return 1; }
	static int RObject(Object o) { return o == null ? 2 : 0; }
	static int RInt(int a) { return a; }
	static int RTwo(int a, int b) { return a + b; }
	static int RFloat(float f) { return (int)(f * 2); }
	static int sOk;
	static int sAll;
	static void Is(int got, int want)
	{
		sAll++;
		if (got == want) { sOk++; } else { Console.WriteLine("{}: {} for {}", sAll, got, want); }
	}

	public static int32 Main()
	{
		Is(C.F(new () => 5), 105);
		Is(C.F(new => R0), 101);
		Is(C.F(new => RObject), 202);
		Is(C.F(new => RInt), 307);
		OfObject held = new => RObject;
		Is(C.F(held), 202);
		C c = scope C(new () => 5);
		Is(c.mKind, 105);
		Is(scope C(new (a, b) => a + b).mKind, 303);
		Is(scope C(new => RObject).mKind, 202);
		Is(scope C(new => RTwo).mKind, 303);
		Is(scope C(=> RFloat).mKind, 605);
		Is(scope C(new => R0, 10).mKind, 411);
		Is(scope C(new (a) => a + 5, 10).mKind, 516);
		C target = scope .(new => RTwo);
		Is(target.mKind, 303);
		Is(c.G(new (a, b) => a - b), 99);
		Is(c.G(new () => 4), 204);
		C d = scope D();
		Is(d.mKind, 312);
		Is(d.V(new => R0), 101);
		Is(d.V(new => RInt), 306);
		Is(c.V(new (n) => n * 2), 210);
		return sOk == sAll ? 42 : (int32)sOk;
	}
}
