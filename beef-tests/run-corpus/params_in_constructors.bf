// expect: 0
// constructors with params
using System;

namespace P1
{
	class A { public int n; public this(params int[] l) { n = l.Count; } } class Program { public static int RunAll() { return scope A(1, 2, 3).n - 3 + scope A().n; } }
}

namespace P2
{
	class A { public int n; public this(String s, params int[] l) { n = l.Count; } } class Program { public static int RunAll() { let a = new A("a", 1, 2); defer delete a; int[] q = scope .(1, 2, 3); return a.n - 2 + scope A("a", params q).n - 3; } }
}

namespace P3
{
	struct A { public int n; public this(params int[] l) { n = l.Count; } } class Program { public static int RunAll() { return A(1, 2, 3).n - 3; } }
}

namespace P4
{
	interface I { } class C : I { } class A { public int n; public this(params I[] l) { n = l.Count; } } class Program { public static int RunAll() { let c = scope C(); A a = scope .(c, c); return a.n - 2; } }
}

namespace P5
{
	class A { public int n; public this(params Span<int> l) { n = l.Length; } } class Program { public static int RunAll() { return scope A(1, 2, 3).n - 3; } }
}

namespace P6
{
	class A { public int n; public this(params int[] l) { n = l.Count; } } class B : A { public this() : base(1, 2) { } } class Program { public static int RunAll() { return scope B().n - 2; } }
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
		return 0;
	}
}
