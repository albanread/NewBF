// expect: 0
// N40: generic extension methods given lambdas, or their type arguments.
using System.Collections;
using System;

namespace P1
{
	struct Vec3 { public float x, y, z; public this(float x, float y, float z) { this.x = x; this.y = y; this.z = z; } public static bool operator ==(Vec3 a, Vec3 b) => a.x == b.x && a.y == b.y && a.z == b.z; public static Vec3 operator +(Vec3 a, Vec3 b) => .(a.x + b.x, a.y + b.y, a.z + b.z); } class Program { public static int RunAll() { Vec3 a = .(3, 4, 0); var b = a + .(3, 4, 0); if (!(b == .(6, 8, 0))) return 1; if (b != .(6, 8, 0)) return 2; return 0; } }
}

namespace P2
{
	static class Util { public static void Each<T>(this List<T> l, delegate void(T) f) { for (let v in l) f(v); } } class Program { public static int RunAll() { let l = scope List<int>() { 1, 2, 3, 4 }; int s = 0; l.Each(scope [&s] (v) => { s += v; }); return s - 10; } }
}

namespace P3
{
	static class Util { public static void Each<T>(this List<T> l, delegate void(T) f) { for (let v in l) f(v); } } class Program { public static int RunAll() { let l = scope List<int>() { 1, 2, 3, 4 }; int s = 0; l.Each(scope [&] (v) => { s += v; }); return s - 10; } }
}

namespace P4
{
	static class Util { public static void Each<T>(this List<T> l, delegate void(T) f) { for (let v in l) f(v); } } class Program { public static int RunAll() { let l = scope List<int>() { 1, 2, 3, 4 }; int s = 0; l.Each((v) => { s += v; }); return s - 10; } }
}

namespace P5
{
	static class Util { public static void Each<T>(this List<T> l, delegate void(T) f) { for (let v in l) f(v); } } class Program { public static int RunAll() { let l = scope List<int>() { 1, 2, 3, 4 }; int s = 0; l.Each(scope (v) => { s += v; }); return s; } }
}

namespace P6
{
	static class Util { public static int CountIf<T>(this Span<T> s, delegate bool(T) p) { int n = 0; for (let v in s) if (p(v)) n++; return n; } } class Program { public static int RunAll() { let l = scope List<int>() { 1, 2, 3, 4 };  Span<int> sp = l; int c = sp.CountIf(scope (v) => v % 2 == 0); return c - 2; } }
}

namespace P7
{
	static class Util { public static TOut Fold2<T, TOut>(this List<T> l, TOut init, delegate TOut(TOut, T) f) { TOut a = init; for (let v in l) a = f(a, v); return a; } } class Program { public static int RunAll() { let l = scope List<int>() { 1, 2, 3, 4 };  double d = l.Fold2<int, double>(0.5, scope (a, v) => a + v); return (int)(d * 2) - 21; } }
}

namespace P8
{
	static class Util { public static TOut Fold2<T, TOut>(this List<T> l, TOut init, delegate TOut(TOut, T) f) { TOut a = init; for (let v in l) a = f(a, v); return a; } } class Program { public static int RunAll() { let l = scope List<int>() { 1, 2, 3, 4 };  double d = l.Fold2(0.5, scope (a, v) => a + v); return (int)(d * 2) - 21; } }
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
		return 0;
	}
}
