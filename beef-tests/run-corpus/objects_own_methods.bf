// expect: 0
// N40: `T(new => OnB)` of this object's OnB; `operator ->` written with a space.
using System;

namespace P1
{
	class Obj { public int mR = 1; public void Release() { mR--; } } struct Ptr<T> where T : Obj { public T mV; public this(T v) { mV = v; } public static T operator ->(Self s) => s.mV; } class Program { public static int RunAll() { let o = scope Obj(); let p = Ptr<Obj>(o); p->Release(); p->mR++; p->mR++; return o.mR - 2; } }
}

namespace P2
{
	class Obj { public int mR = 1; public void Release() { mR--; } } struct Ptr { public Obj mV; public this(Obj v) { mV = v; } public static Obj operator ->(Self s) => s.mV; } class Program { public static int RunAll() { let o = scope Obj(); let p = Ptr(o); p->Release(); p->mR++; p->mR++; return o.mR - 2; } }
}

namespace P3
{
	class Obj { public int mR = 1; public void Release() { mR--; } public int G() => mR; } struct Ptr { public Obj mV; public this(Obj v) { mV = v; } public static Obj operator ->(Self s) => s.mV; } class Program { public static int RunAll() { let o = scope Obj(); let p = Ptr(o); int k = p->G(); return k - 1; } }
}

namespace P4
{
	class Obj { public int mR = 1; public void Release() { mR--; } public int G() => mR; } struct Ptr { public Obj mV; public this(Obj v) { mV = v; } public static Obj operator ->(Ptr s) => s.mV; } class Program { public static int RunAll() { let o = scope Obj(); let p = Ptr(o); p->Release(); return o.mR; } }
}

namespace P5
{
	class Obj { public int mR = 1; } struct Ptr { public Obj mV; public this(Obj v) { mV = v; } public static Obj operator ->(Self s) => s.mV; } class Program { public static int RunAll() { let o = scope Obj(); let p = Ptr(o); p->mR = 3; p->mR += 2; p->mR++; return o.mR - 6; } }
}

namespace P6
{
	class T { public delegate void() mOn ~ delete _; public this(delegate void() on) { mOn = on; } } class App { int mB; void OnB() { mB += 2; } public this() { let t = scope T(new => OnB); t.mOn(); } public static int Go() { return scope App().mB - 2; } } class Program { public static int RunAll() => App.Go(); }
}

namespace P7
{
	class T { public delegate void() mOn ~ delete _; public this(delegate void() on) { mOn = on; } } class App { int mB; void OnB() { mB += 2; } public void G() { let t = scope T(new => OnB); t.mOn(); } public static int Go() { return scope App()..G().mB - 2; } } class Program { public static int RunAll() => App.Go(); }
}

namespace P8
{
	class T { public delegate void() mOn ~ delete _; public void Set(delegate void() on) { mOn = on; } } class App { int mB; void OnB() { mB += 2; } public void G() { let t = scope T(); t.Set(new => OnB); t.mOn(); } public static int Go() { return scope App()..G().mB - 2; } } class Program { public static int RunAll() => App.Go(); }
}

namespace P9
{
	class T { public delegate void() mOn ~ delete _; public void Set(delegate void() on) { mOn = on; } } class App { int mB; void OnB() { mB += 2; } public void G() { let t = scope T(); t.Set(new => this.OnB); t.mOn(); } public static int Go() { return scope App()..G().mB - 2; } } class Program { public static int RunAll() => App.Go(); }
}

namespace P10
{
	class T { public delegate void() mOn ~ delete _; public this(delegate void() on) { mOn = on; } } class App { static int sB; static void OnB() { sB += 2; } public void G() { let t = scope T(new => OnB); t.mOn(); } public static int Go() { scope App().G(); return sB - 2; } } class Program { public static int RunAll() => App.Go(); }
}

namespace P11
{
	class T { public delegate void(int) mOn ~ delete _; public this(int k, delegate void(int) on) { mOn = on; } } class App { int mB; void OnB(int n) { mB += n; } public void G() { T t = scope .(1, new => OnB); t.mOn(2); } public static int Go() { return scope App()..G().mB - 2; } } class Program { public static int RunAll() => App.Go(); }
}

namespace P12
{
	class T { public delegate void(int) mOn ~ delete _; public this(int k, delegate void(int) on) { mOn = on; } } class App { int mB; void OnB(int n) { mB += n; } public void G() { T t = scope .(1, new => this.OnB); t.mOn(2); } public static int Go() { return scope App()..G().mB - 2; } } class Program { public static int RunAll() => App.Go(); }
}

class Program
{
	public static int Main()
	{
		if (P1.Program.RunAll() != 0) { Console.WriteLine("P1: {}", P1.Program.RunAll()); return 1; }
		if (P2.Program.RunAll() != 0) { Console.WriteLine("P2: {}", P2.Program.RunAll()); return 2; }
		if (P3.Program.RunAll() != 0) { Console.WriteLine("P3: {}", P3.Program.RunAll()); return 3; }
		if (P4.Program.RunAll() != 0) { Console.WriteLine("P4: {}", P4.Program.RunAll()); return 4; }
		if (P5.Program.RunAll() != 0) { Console.WriteLine("P5: {}", P5.Program.RunAll()); return 5; }
		if (P6.Program.RunAll() != 0) { Console.WriteLine("P6: {}", P6.Program.RunAll()); return 6; }
		if (P7.Program.RunAll() != 0) { Console.WriteLine("P7: {}", P7.Program.RunAll()); return 7; }
		if (P8.Program.RunAll() != 0) { Console.WriteLine("P8: {}", P8.Program.RunAll()); return 8; }
		if (P9.Program.RunAll() != 0) { Console.WriteLine("P9: {}", P9.Program.RunAll()); return 9; }
		if (P10.Program.RunAll() != 0) { Console.WriteLine("P10: {}", P10.Program.RunAll()); return 10; }
		if (P11.Program.RunAll() != 0) { Console.WriteLine("P11: {}", P11.Program.RunAll()); return 11; }
		if (P12.Program.RunAll() != 0) { Console.WriteLine("P12: {}", P12.Program.RunAll()); return 12; }
		return 0;
	}
}
