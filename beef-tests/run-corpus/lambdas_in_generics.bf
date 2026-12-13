// expect: 0
// N40: a lambda in generic code is a function of its own for each instance (one body served them all, as the last wanted it), and one in a generic type inside another is found at all.
using System.Collections;
using System;

namespace P1
{
	static class En { static class Cm<T> where int : operator T <=> T { typealias TC = delegate int(T lhs, T rhs); public readonly static TC C = (new (lhs, rhs) => lhs <=> rhs) ~ delete _; } public static int G<T>(T a, T b) where int : operator T <=> T { let c = Cm<T>.C; return c(a, b); } } class Program { public static int RunAll() { return En.G(3, 4) + 1; } }
}

namespace P2
{
	class Program { public static int RunAll() { let h = scope HashSet<int>(); h.Add(3); HashSet<int>.Enumerator e = h.GetEnumerator(); int n = 0; while (e.GetNext() case .Ok(let v)) n += v; let l = scope List<int>() { 4, 5 }; Span<int> s = l; Span<int>.Enumerator f = s.GetEnumerator(); while (f.GetNext() case .Ok(let v)) n += v; List<int>.Enumerator g = l.GetEnumerator(); while (g.GetNext() case .Ok(let v)) n += v; return n - 21; } }
}

namespace P3
{
	struct By<T> { public List<delegate int(T, T)> mC; public this(List<delegate int(T, T)> c) { mC = c; } public Self Then<K, TD, TC>(TD key, TC cmp) mut where TD : delegate K(T) where TC : delegate int(K l, K r) { return this; } public Self Then<K, TD>(TD key) where TD : delegate K(T) where int : operator K <=> K { return this; } } class Program { public static int RunAll() { let l = scope List<delegate int((int x, int y), (int x, int y))>(); var b = By<(int x, int y)>(l); b = b.Then((it) => it.x); b = b.Then((it) => it.x, (l, r) => l <=> r); return b.mC.Count; } }
}

namespace P4
{
	class B { delegate int(int, int) mC = (new (a, b) => a - b) ~ delete _; delegate int(int) mD ~ delete _; public this() { mD = (new (a) => a + 1); } public int Go() => mC(4, 3) + mD(1); } class Program { public static int RunAll() { let b = scope B(); return b.Go() - 3; } }
}

namespace P5
{
	class Program { public static int RunAll() { let d = scope Dictionary<int, int>(); d[1] = 10; int n = 0; var k = d.Keys; while (k.GetNext() case .Ok(let v)) n += v; var w = d.Values; while (w.GetNext() case .Ok(let v)) n += v; let q = scope Queue<int>(); q.Add(5); Queue<int>.Enumerator e = q.GetEnumerator(); while (e.GetNext() case .Ok(let v)) n += v; return n - 16; } }
}

namespace P6
{
	static class En { static class Cm<T> { public static int F() { delegate int(int) d = scope (l) => 3; return d(1); } } public static int G<T>(T a) { return Cm<T>.F(); } } class Program { public static int RunAll() { return En.G(3) - 3; } }
}

namespace P7
{
	static class En { static class Cm<T> { public static int F() { delegate int(int) d = scope (l) => 3; return d(1); } } public static int G(int a) { return Cm<int>.F(); } } class Program { public static int RunAll() { return En.G(3) - 3; } }
}

namespace P8
{
	static class Cm<T> { public static delegate int(T) C = new (l) => l.Foo() ~ delete _; } class Program { public static int RunAll() { return 0; } }
}

namespace P9
{
	static class En { static class Cm<T> { public static delegate int(T) C = new (l) => l.Foo() ~ delete _; } } class Program { public static int RunAll() { return 0; } }
}

namespace P10
{
	namespace A.B { static { static class Cm<T> { public static delegate int(T) C = new (l) => l.Foo() ~ delete _; } } } class Program { public static int RunAll() { return 0; } }
}

namespace P11
{
	static class En { static class Cm<T> where bool : operator T < T { public static delegate bool(T, T) C = new (l, r) => l < r ~ delete _; } public static bool G<T>(T a, T b) where bool : operator T < T { return Cm<T>.C(a, b); } } class Program { public static int RunAll() { int n = 0; if (En.G(3, 4)) n++; if (En.G(3.5, 4.5)) n += 2; if (En.G<uint8>(200, 10)) n += 4; if (En.G<int8>(-3, 3)) n += 8; return n - 11; } }
}

namespace P12
{
	class Cm<T> where bool : operator T < T { public bool F(T a, T b) { delegate bool(T, T) c = scope (l, r) => l < r; return c(a, b); } } class Program { public static int RunAll() { int n = 0; if (scope Cm<uint8>().F(200, 10)) n += 4; if (scope Cm<int8>().F(-3, 3)) n += 8; return n - 8; } }
}

namespace P13
{
	class Program { static bool F<T>(T a, T b) where bool : operator T < T { delegate bool(T, T) c = scope (l, r) => l < r; return c(a, b); } public static int RunAll() { int n = 0; if (F<uint8>(200, 10)) n += 4; if (F<int8>(-3, 3)) n += 8; return n - 8; } }
}

namespace P14
{
	class Cm<T> where bool : operator T < T { public delegate bool(T, T) mC = new (l, r) => l < r ~ delete _; } class Program { public static int RunAll() { int n = 0; if (scope Cm<uint8>().mC(200, 10)) n += 4; if (scope Cm<int8>().mC(-3, 3)) n += 8; return n - 8; } }
}

namespace P15
{
	class Cm<T> where bool : operator T < T { public static bool A(T a, T b, delegate bool(T, T) d) => d(a, b); public bool F(T a, T b) { return A(a, b, scope (l, r) => l < r); } } class Program { public static int RunAll() { int n = 0; if (scope Cm<uint8>().F(200, 10)) n += 4; if (scope Cm<int8>().F(-3, 3)) n += 8; return n - 8; } }
}

namespace P16
{
	class Cm<T> where bool : operator T < T { public static delegate bool(T, T) C = new (l, r) => l < r ~ delete _; } class Program { public static int RunAll() { int n = 0; if (Cm<uint8>.C(200, 10)) n += 4; if (Cm<int8>.C(-3, 3)) n += 8; return n - 8; } }
}

namespace P17
{
	class Cm<T> { static int S() { return strideof(T); } public int F() { delegate int(int) c = scope (l) => S(); return c(1); } } class Program { public static int RunAll() { return scope Cm<uint8>().F() * 10 + scope Cm<int>().F() - 18; } }
}

namespace P18
{
	class Program { static int F<T>(T a) { function int(T) c = (l) => strideof(T); delegate int() d = scope () => { T q = a; let t = scope String(); t.Append(typeof(T).GetName(.. scope .())); return t.Length + strideof(T); }; return c(a) * 100 + d(); } public static int RunAll() { return F<int8>(1) + F<int>(2) + F<String>("a") - (100 + 5) - (800 + 11) - (814); } }
}

namespace P19
{
	class Program { static int F<T>(T a) { int n = 0; int G(int k) { delegate int(int) d = scope [&] (x) => { n += x; return strideof(T) + k; }; return d(k); } return G(1) * 10 + n; } public static int RunAll() { return F<int8>(1) + F<int32>(2) - 21 - 51; } }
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
		return 0;
	}
}
