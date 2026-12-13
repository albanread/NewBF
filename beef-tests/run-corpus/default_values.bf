// expect: 0
// N40: `default` beside what it is compared with and in a `?:`, and of types only a type can be (`default(int*)`).
using System.Collections;
using System;

namespace P1
{
	class Program { public static int RunAll() { int x = 3; if (x == default) return 1; x = 0; if (x != default) return 2; return 0; } }
}

namespace P2
{
	struct P { public int a, b; } class Program { public static int RunAll() { P p = .(); if (p != default) return 1; p.a = 2; if (p == default) return 2; return 0; } }
}

namespace P3
{
	class Program { public static int RunAll() { int x = 4; String s = null; if (s != default) return 1; bool b = true; int y = b ? default : x; let z = b ? x : default; return y + z - 4; } }
}

namespace P4
{
	class Program { static int F(int a, float f) => a + (int)f; static T G<T>(T a) where bool : operator T == T { if (a == default) return a; return default; } public static int RunAll() { if (F(default, 2) != 2) return 1; return G(5) + G(0); } }
}

namespace P5
{
	class Program { public static int RunAll() { int? n = null; if (n != default) return 1; (int, int) t = default; if (t != default) return 2; if (default == t) {} else return 3; StringView v = default; if (v == default) return 0; return 4; } }
}

namespace P6
{
	enum E { A, B } class Program { public static int RunAll() { E e = .B; if (e == default) return 1; char8 c = 'a'; if (c == default) return 2; float f = 0; if (f == default) return 0; return 4; } }
}

namespace P7
{
	class Program { public static int RunAll() { let l = scope List<int>(); l.Add(default); l.Add(7); l[1] = default; int s = 0; for (let x in l) s += x; var d = scope Dictionary<int, int>(); d[3] = default; return s + d[3]; } }
}

namespace P8
{
	class Program { static int H(bool b) { return b ? default : 4; } static int J(bool b) { int k = b ? 5 : default; return k; } public static int RunAll() { let z = H(false) + J(false) + H(true); String s = z > 4 ? "a" : default; return s == null ? z - 4 : 9; } }
}

namespace P9
{
	class Program { public static int RunAll() { (int, int) t = default; if (t != default) return 2; t.0 = 1; if (default == t) return 3; return 0; } }
}

namespace P10
{
	class Program { public static int RunAll() { (int, int) t = ((int, int))default; int[] a = (int[])default; int* q = (int*)default; int? k = (int?)default; if (a != null || q != null || k != null) return 1; return t.0; } }
}

namespace P11
{
	class Program { static int F<T>(T x) { return sizeof(T); } public static int RunAll() { if (F((int*)default) != 8) return 1; if (F((int32[2])default) != 8) return 2;  let v = (int32)default; if (F(v) != 4) return 3; return F(((int8, int8))default) - 2; } }
}

namespace P12
{
	class Program { static T D<T>() => default(T); static T* E<T>() => default(T*); public static int RunAll() { (int, int) t = default((int, int)); int[] a = default(int[]); let q = default(int*); int? k = default(int?); if (a != null || q != null || k != null || E<int>() != null) return 1; return t.0 + D<int>(); } }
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
