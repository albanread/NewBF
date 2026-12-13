// expect: 0
// structs with padding at their end in arrays, lists, dictionaries and queues; arrays of two dimensions deleted through a let
using System.Collections;
using System;

namespace P1
{
	struct S { public int64 a; public int8 b; } class Program { static int F<T>() { return strideof(T) * 100 + sizeof(T); } public static int RunAll() { return F<S>() - 1609 + F<int32>() - 404 + strideof(S) - 16; } }
}

namespace P2
{
	struct S : IHashable { public int64 a; public int8 b; public this(int i) { a = i; b = (.)i; } public int GetHashCode() => a; public static bool operator==(S x, S y) => x.a == y.a && x.b == y.b; } class Program { public static int RunAll() { int t = 0; let l = scope List<S>(); let d = scope Dictionary<S, S>(); let h = scope HashSet<S>(); let q = scope Queue<S>(); for (int i < 100) { let s = S(i); l.Add(s); d[s] = s; h.Add(s); q.Add(s); } for (let s in l) t += s.a + s.b; for (let (k, v) in d) t += v.b - k.b; for (let k in h) t += k.a; while (!q.IsEmpty) t += q.PopFront().b; return t - 4950 * 4; } }
}

namespace P3
{
	struct S { public int64 a; public int8 b; public this(int i) { a = i; b = (.)i; } } class Program { public static int RunAll() { int t = 0; S[] a = new S[100]; for (int i < 100) a[i] = S(i); S[] b = new S[100]; a.CopyTo(b); for (let s in b) t += s.a + s.b; let l = scope List<S>(a.GetEnumerator()); t += l[99].b - 99; let c = new S[2, 50]; c[1, 49] = S(3); t += c[1, 49].b - 3; let e = new S[](S(1), S(2), S(3)); t += e[2].b - 3; S* p = new S[7]*; p[6] = S(6); t += p[6].b - 6; S[5] f = default; f[4] = S(4); let m = scope List<S>(); for (let s in f) m.Add(s); t += m[4].b - 4; let x = new box S(5); t += ((S)x).b - 5; let y = new S(5); delete y; delete a; delete b; delete c; delete e; delete p; delete x; return t - 9900; } }
}

namespace P4
{
	struct S { public int64 a; public int8 b; public this(int i) { a = i; b = (.)i; } } class Program { public static int RunAll() { S[] a = new S[100]; for (int i < 100) a[i] = S(i); int t = a[99].b - 99; delete a; return t; } }
}

namespace P5
{
	struct S { public int64 a; public int8 b; public this(int i) { a = i; b = (.)i; } } class Program { public static int RunAll() { let c = new S[2, 50]; c[1, 49] = S(3); int t = c[1, 49].b - 3; delete c; return t; } }
}

namespace P6
{
	struct S { public int64 a; public int8 b; public this(int i) { a = i; b = (.)i; } } class Program { public static int RunAll() { let e = new S[](S(1), S(2), S(3)); int t = e[2].b - 3; delete e; return t; } }
}

namespace P7
{
	struct S { public int64 a; public int8 b; public this(int i) { a = i; b = (.)i; } } class Program { public static int RunAll() { S* p = new S[7]*; p[6] = S(6); int t = p[6].b - 6; delete p; return t; } }
}

namespace P8
{
	struct S { public int64 a; public int8 b; public this(int i) { a = i; b = (.)i; } } class Program { public static int RunAll() { let x = new box S(5); int t = ((S)x).b - 5; delete x; return t; } }
}

namespace P9
{
	struct S { public int64 a; public int8 b; public this(int i) { a = i; b = (.)i; } } class Program { public static int RunAll() { let y = new S(5); int t = y.b - 5; delete y; return t; } }
}

namespace P10
{
	struct S { public int a; } class Program { public static int RunAll() { let c = new S[2, 50]; delete c; return 0; } }
}

namespace P11
{
	class Program { public static int RunAll() { let c = new int[2, 50]; delete c; return 0; } }
}

namespace P12
{
	struct S { public int a; } class Program { public static int RunAll() { S[,] c = new S[2, 50]; delete c; return 0; } }
}

namespace P13
{
	struct S { public int a; } class Program { S[,] c = new S[2, 50] ~ delete _; public static int RunAll() { let p = scope Program(); return p.c.Count - 100; } }
}

namespace P14
{
	struct S { public int a; } class Program { public static int RunAll() { let c = new S[2]; delete c; return 0; } }
}

namespace P15
{
	class Program { public static int RunAll() { let c = new int[,]((1, 2), (3, 4)); let d = scope int[2, 3]; d[1, 2] = c[1, 1]; int t = d[1, 2] - 4 + c.Count - 4; delete c; return t; } }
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
		return 0;
	}
}
