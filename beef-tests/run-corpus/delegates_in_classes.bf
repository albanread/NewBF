// expect: 0
// N40: a field given a lambda where it is declared, a property of a delegate type (read, set, called, invoked, through an interface), and `scope C().F() * 2`.
using System.Collections;
using System;

namespace P1
{
	class B { delegate int(int, int) mC = new (a, b) => a - b ~ delete _; public int Go() { return mC(4, 3); } } class Program { public static int RunAll() { let b = scope B(); return b.Go() - 1; } }
}

namespace P2
{
	class B { public delegate int(int, int) mC = new (a, b) => a - b; public int Go() { return mC(4, 3); } public ~this() { delete mC; } } class Program { public static int RunAll() { let b = scope B(); return b.Go() - 1; } }
}

namespace P3
{
	class B { public delegate int(int, int) mC = new (a, b) => a - b ~ delete _; } class Program { public static int RunAll() { let b = scope B(); return b.mC(4, 3) - 1; } }
}

namespace P4
{
	class B { public delegate int(int, int) mC ~ delete _; public this() { mC = new (a, b) => a - b; } } class Program { public static int RunAll() { let b = scope B(); return b.mC(4, 3) - 1; } }
}

namespace P5
{
	class C { public int F() { return 3; } } class Program { public static int RunAll() { return scope C().F() - 3; } }
}

namespace P6
{
	class C { public int F() { return 3; } } class Program { public static int RunAll() { return scope C().F() * 10 - 30; } }
}

namespace P7
{
	class C { public int F() { return 3; } } class Program { public static int RunAll() { int k = scope C().F() + scope C().F() - 6; return k; } }
}

namespace P8
{
	class B { public delegate int(int) mC = new (a) => a ~ delete _; } class Program { public static int RunAll() { let b = scope B(); return b.mC(4) - 4; } }
}

namespace P9
{
	class B { public Func<int, int> mC = new (a) => a ~ delete _; } class Program { public static int RunAll() { let b = scope B(); return b.mC(4) - 4; } }
}

namespace P10
{
	class B { delegate int D(int a); public D mC = new (a) => a ~ delete _; } class Program { public static int RunAll() { let b = scope B(); return b.mC(4) - 4; } }
}

namespace P11
{
	class B { public function int(int) mC = (a) => a; } class Program { public static int RunAll() { let b = scope B(); return b.mC(4) - 4; } }
}

namespace P12
{
	class B { public delegate int(int) mC { get; set; } = new (a) => a ~ delete _; } class Program { public static int RunAll() { let b = scope B(); return b.mC(4) - 4; } }
}

namespace P13
{
	class B { public delegate int() mC = new () => 4 ~ delete _; } class Program { public static int RunAll() { let b = scope B(); return b.mC() - 4; } }
}

namespace P14
{
	class B { public delegate int(int) D { get; set; } public ~this() { delete D; } } class Program { public static int RunAll() { let b = scope B(); b.D = new (a) => a; return b.D(4) - 4; } }
}

namespace P15
{
	class B { delegate int(int) mD ~ delete _; public delegate int(int) D { get { return mD; } set { delete mD; mD = value; } } } class Program { public static int RunAll() { let b = scope B(); b.D = new (a) => a; let k = b.D; return b.D(4) + k(1) - 5; } }
}

namespace P16
{
	class B { public delegate int(int) D { get; set; } ~ delete _; public int Go() { return D(4) + this.D(1); } } class Program { public static int RunAll() { let b = scope B(); b.D = new (a) => a; return b.Go() - 5; } }
}

namespace P17
{
	class B { public Action<int> D { get; private set; } = new (a) => { sN = a; } ~ delete _; public static int sN; } class Program { public static int RunAll() { let b = scope B(); b.D(4); return B.sN - 4; } }
}

namespace P18
{
	class B { public Func<int, int> F ~ delete _; public int Apply(int n) => F != null ? F(n) : 0; } class Program { public static int RunAll() { let b = scope B() { F = new (a) => a * 2 }; return b.Apply(4) - 8; } }
}

namespace P19
{
	class B<T> { public delegate T(T) D { get; set; } = new (a) => a ~ delete _; public T Go(T v) => D(v); } class Program { public static int RunAll() { let b = scope B<int>(); let s = scope B<String>(); return b.D(4) + b.Go(1) + s.Go("ab").Length - 7; } }
}

namespace P20
{
	interface IH { Action<int> H { get; set; } } class B : IH { public Action<int> H { get; set; } ~ delete _; } class Program { public static int RunAll() { int n = 0; IH b = scope B(); b.H = new [&] (a) => { n += a; }; b.H(4); b.H?.Invoke(2); return n - 6; } }
}

namespace P21
{
	static class S { public static delegate int(int) D { get; set; } public static function int(int) F { get; set; } } class Program { static int Tw(int a) => a * 2; public static int RunAll() { S.D = scope (a) => a; S.F = => Tw; int r = S.D(4) + S.F(1) - 6; S.F = (a) => a * 3; return r + S.F(1) - 3; } }
}

namespace P22
{
	class B { public delegate int(int) D { get; set; } } class Program { public static int RunAll() { let b = scope B(); delegate int(int) k = scope (a) => a; b.D = k; return b.D(4) - 4; } }
}

namespace P23
{
	class B { public delegate int(int) D { get; set; } } class Program { public static int RunAll() { let b = scope B(); delegate int(int) k = scope (a) => a; b.D = k; let j = b.D; return j(4) - 4; } }
}

namespace P24
{
	class B { public delegate int(int) D { get; set; } } class Program { public static int RunAll() { let b = scope B(); b.D = scope (a) => a; let j = b.D; return j(4) - 4; } }
}

namespace P25
{
	class B { public delegate int(int) D { get; set; } } class Program { public static int RunAll() { let b = scope B(); b.D = new (a) => a; delete b.D; return 0; } }
}

namespace P26
{
	class B { delegate int(int) mD ~ delete _; public delegate int(int) D { get { return mD; } set { delete mD; mD = value; } } public int V { get => D(1); } } class Program { public static int RunAll() { let b = scope B(); int k = 7; b.D = new (a) => a + k; b.D = new (a) => a + k; let e = b.D; return b.D(4) + e(1) + b.V - 27; } }
}

namespace P27
{
	class B { public static delegate int(int) D { get; set; } public static delegate int(int) G { get { return D; } set { D = value; } } } class Program { public static int RunAll() { int k = 7; delegate int(int) f = scope (a) => a + k; B.D = f; B.G = f; return B.D(4) + B.G(1) - 19; } }
}

namespace P28
{
	abstract class B { public abstract delegate int(int) D { get; } public virtual delegate int(int) E { get { return null; } } } class C : B { delegate int(int) mD = new (a) => a + 1 ~ delete _; public override delegate int(int) D => mD; public override delegate int(int) E => mD; } class Program { public static int RunAll() { B b = scope C(); if (b.E == null) return 1; return b.D(4) + b.E(1) - 7; } }
}

namespace P29
{
	class Button { public String mT = new .() ~ delete _; public Event<delegate void(int)> OnClick ~ _.Dispose(); public Action<int> Hover { get; set; } ~ delete _; public void Click(int n) { OnClick(n); Hover?.Invoke(n); if (Hover != null) Hover(n); } } class Program { public static int RunAll() { int t = 0; let b = scope Button(); b.OnClick.Add(new [&] (n) => { t += n; }); b.Hover = new [&] (n) => { t += n * 10; }; b.Click(1); return t - 21; } }
}

namespace P30
{
	class Button { public Action<int> Hover { get; set; } ~ delete _; public void Click(int n) { Hover(n); } } class Program { public static int RunAll() { let b = scope Button(); b.Hover = new (n) => { }; b.Click(1); return 0; } }
}

namespace P31
{
	class Button { public Action<int> Hover { get; set; } ~ delete _; public void Click(int n) { if (Hover != null) Hover(n); } } class Program { public static int RunAll() { let b = scope Button(); b.Hover = new (n) => { }; b.Click(1); return 0; } }
}

namespace P32
{
	class Button { public Action<int> Hover { get; set; } ~ delete _; public void Click(int n) { Hover?.Invoke(n); } } class Program { public static int RunAll() { let b = scope Button(); b.Hover = new (n) => { }; b.Click(1); return 0; } }
}

namespace P33
{
	class Button { public Action<int> Hover { get; set; } ~ delete _; public void Click(int n) { Hover.Invoke(n); } } class Program { public static int RunAll() { let b = scope Button(); b.Hover = new (n) => { }; b.Click(1); return 0; } }
}

namespace P34
{
	interface IH { Action<int> H { get; set; } } class B : IH { public Action<int> H { get; set; } ~ delete _; } class Program { public static int RunAll() { IH b = scope B(); b.H = new (a) => { }; b.H(4); return 0; } }
}

namespace P35
{
	interface IH { Action<int> H { get; set; } } class B : IH { public Action<int> H { get; set; } ~ delete _; } class Program { public static int RunAll() { IH b = scope B(); b.H = new (a) => { };  let k = b.H; k(1); b.H.Invoke(4); return 0; } }
}

namespace P36
{
	class B { public delegate int(int) D { get; set; } = new (a) => a * 2 ~ delete _; public delegate int(int) mF = new (a) => a * 3 ~ delete _; } class Program { static delegate int(int) sG = new (a) => a * 5 ~ delete _; static int Ap(delegate int(int) d) => d.Invoke(1); public static int RunAll() { let b = scope B(); int r = b.D.Invoke(1) + b.mF.Invoke(1) + sG.Invoke(1) + Ap(b.D) + Ap(b.mF) + Ap(sG); int? k = b.D?.Invoke(1); int j = b.mF?.Invoke(1) ?? 9; return r + k.Value + j - 25; } }
}

namespace P37
{
	class B { List<Action<int>> mL = new .() ~ DeleteContainerAndItems!(_); public void Add(Action<int> a) { mL.Add(a); } public void Fire(int n) { for (let a in mL) a(n); mL[0](n); mL[0].Invoke(n); for (let a in mL) a.Invoke(n); } } class Program { public static int RunAll() { int s = 0; let b = scope B(); b.Add(new [&] (n) => { s += n; }); b.Fire(2); return s - 8; } }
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
		if (P13.Program.RunAll() != 0) { Console.WriteLine("P13: {}", P13.Program.RunAll()); return 13; }
		if (P14.Program.RunAll() != 0) { Console.WriteLine("P14: {}", P14.Program.RunAll()); return 14; }
		if (P15.Program.RunAll() != 0) { Console.WriteLine("P15: {}", P15.Program.RunAll()); return 15; }
		if (P16.Program.RunAll() != 0) { Console.WriteLine("P16: {}", P16.Program.RunAll()); return 16; }
		if (P17.Program.RunAll() != 0) { Console.WriteLine("P17: {}", P17.Program.RunAll()); return 17; }
		if (P18.Program.RunAll() != 0) { Console.WriteLine("P18: {}", P18.Program.RunAll()); return 18; }
		if (P19.Program.RunAll() != 0) { Console.WriteLine("P19: {}", P19.Program.RunAll()); return 19; }
		if (P20.Program.RunAll() != 0) { Console.WriteLine("P20: {}", P20.Program.RunAll()); return 20; }
		if (P21.Program.RunAll() != 0) { Console.WriteLine("P21: {}", P21.Program.RunAll()); return 21; }
		if (P22.Program.RunAll() != 0) { Console.WriteLine("P22: {}", P22.Program.RunAll()); return 22; }
		if (P23.Program.RunAll() != 0) { Console.WriteLine("P23: {}", P23.Program.RunAll()); return 23; }
		if (P24.Program.RunAll() != 0) { Console.WriteLine("P24: {}", P24.Program.RunAll()); return 24; }
		if (P25.Program.RunAll() != 0) { Console.WriteLine("P25: {}", P25.Program.RunAll()); return 25; }
		if (P26.Program.RunAll() != 0) { Console.WriteLine("P26: {}", P26.Program.RunAll()); return 26; }
		if (P27.Program.RunAll() != 0) { Console.WriteLine("P27: {}", P27.Program.RunAll()); return 27; }
		if (P28.Program.RunAll() != 0) { Console.WriteLine("P28: {}", P28.Program.RunAll()); return 28; }
		if (P29.Program.RunAll() != 0) { Console.WriteLine("P29: {}", P29.Program.RunAll()); return 29; }
		if (P30.Program.RunAll() != 0) { Console.WriteLine("P30: {}", P30.Program.RunAll()); return 30; }
		if (P31.Program.RunAll() != 0) { Console.WriteLine("P31: {}", P31.Program.RunAll()); return 31; }
		if (P32.Program.RunAll() != 0) { Console.WriteLine("P32: {}", P32.Program.RunAll()); return 32; }
		if (P33.Program.RunAll() != 0) { Console.WriteLine("P33: {}", P33.Program.RunAll()); return 33; }
		if (P34.Program.RunAll() != 0) { Console.WriteLine("P34: {}", P34.Program.RunAll()); return 34; }
		if (P35.Program.RunAll() != 0) { Console.WriteLine("P35: {}", P35.Program.RunAll()); return 35; }
		if (P36.Program.RunAll() != 0) { Console.WriteLine("P36: {}", P36.Program.RunAll()); return 36; }
		if (P37.Program.RunAll() != 0) { Console.WriteLine("P37: {}", P37.Program.RunAll()); return 37; }
		return 0;
	}
}
