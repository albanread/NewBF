// expect: 0
// N40: the operators that an enum of plain numbers, or a struct of a number, declares.
using System;

namespace P1
{
	enum Dir { N, E, S, W; public static Dir operator +(Dir d, int n) => (Dir)(((int)d + n) % 4); public static Dir operator -(Dir d) => (Dir)(((int)d + 2) % 4); public static Dir operator ++(Dir d) => d + 1; public static Dir operator ~(Dir d) => .N; public static bool operator !(Dir d) => d == .N; } class Program { public static int RunAll() { Dir d = .W; let a = d + 2; d += 3; let b = -d; d++; ++d; let c = ~d + 3; return (int)a - 1 + (int)b + (int)d + (int)c - 3 + (!d && !(Dir.S + 2) ? 0 : 1); } }
}

namespace P2
{
	enum Dir { N, E, S, W; public static Dir operator +(Dir d, Dir n) => (Dir)(((int)d + (int)n) % 4); public static Dir operator *(int n, Dir d) => (Dir)(((int)d * n) % 4); public static int operator <=>(Dir a, Dir b) => (int)b - (int)a; } class Program { public static int RunAll() { Dir d = .W; let b = d + .S; let c = 3 * d; Dir[2] v = .(.N, .S); v[1] += .E; return (int)b - 1 + (int)c - 1 + (d < b && !(b < d) && b > d ? 0 : 1) + (d <=> b) + 2 + (int)v[1] - 3; } }
}

namespace P3
{
	struct Id : int32 { public static Id operator +(Id a, int n) => (Id)((int32)a + (int32)n * 10); public static Id operator -(Id a) => (Id)99; public static bool operator ==(Id a, Id b) => (int32)a % 10 == (int32)b % 10; } class Program { public static int RunAll() { Id i = (.)3; let j = i + 2; i += 1; let k = -i; return (int32)j - 23 + (int32)i - 13 + (int32)k - 99 + (i == j && i != k ? 0 : 1); } }
}

class Program
{
	public static int Main()
	{
		if (P1.Program.RunAll() != 0) { Console.WriteLine("P1: {}", P1.Program.RunAll()); return 1; }
		if (P2.Program.RunAll() != 0) { Console.WriteLine("P2: {}", P2.Program.RunAll()); return 2; }
		if (P3.Program.RunAll() != 0) { Console.WriteLine("P3: {}", P3.Program.RunAll()); return 3; }
		return 0;
	}
}
