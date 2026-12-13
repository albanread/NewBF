// expect: 0
// N40: types, generic methods and extension methods of one name in two namespaces.
using System;

namespace P1
{
	namespace A { class X { public int G<T>(T a) => 1; } class Z { public static int Q() { let x = scope X(); return x.G<int>(3); } } } namespace B { class X { public int G<T>(T a) => 2; } class Z { public static int Q() { let x = scope X(); return x.G<int>(3); } } } class Program { public static int RunAll() { return A.Z.Q() * 10 + B.Z.Q() - 12; } }
}

namespace P2
{
	namespace A { class X { public int G<T>(T a) => 1; } class Z { public static int Q() { let x = scope X(); return x.G(3); } } } namespace B { class X { public int G<T>(T a) => 2; } class Z { public static int Q() { let x = scope X(); return x.G(3); } } } class Program { public static int RunAll() { return A.Z.Q() * 10 + B.Z.Q() - 12; } }
}

namespace P3
{
	namespace A { class X { public int G<T>(T a) => 1; } class Z { public static int Q() { return scope X().G<int>(3); } } } class Program { public static int RunAll() { return A.Z.Q() - 1; } }
}

namespace P4
{
	namespace A { class X { public int G<T>(T a) => 1; } class Z { public static int Q() { return scope X().G(3); } } } class Program { public static int RunAll() { return A.Z.Q() - 1; } }
}

namespace P5
{
	class X { public int G<T>(T a) => 1; }  class Program { public static int RunAll() { return (scope X()).G<int>(3) - 1; } }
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
		return 0;
	}
}
