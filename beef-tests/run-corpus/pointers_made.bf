// expect: 0
// numbers and structs made with new and scope, which give pointers
using System;

namespace P1
{
	class Program { public static int RunAll() { int* p = new int; *p = 4; int r = *p; delete p; return r - 4; } }
}

namespace P2
{
	class Program { public static int RunAll() { var p = new int(); *p = 4; int r = *p; delete p; return r - 4; } }
}

namespace P3
{
	class Program { public static int RunAll() { let p = scope float(); *p = 4; return (int)*p - 4; } }
}

namespace P4
{
	class Program { int* mP ~ delete _; this() { mP = new .(); *mP = 3; } public static int RunAll() { let p = scope Program(); return *p.mP - 3; } }
}

namespace P5
{
	class Program { struct S { public int a = 3; } public static int RunAll() { S* p = new S; let q = new S(); int r = p.a + q.a; delete p; delete q; return r - 6; } }
}

namespace P6
{
	class Program { static T* Mk<T>() where T : struct { return new T(); } public static int RunAll() { let p = Mk<int>(); int r = *p; delete p; return r; } }
}

namespace P7
{
	enum E { A, B } class Program { public static int RunAll() { E* p = new E(); *p = .B; bool b = *p == .B; delete p; int** pp = scope int*(); let z = *pp == null; return b && z ? 0 : 1; } }
}

namespace P8
{
	class Program { struct S { public int a = 3; } S* mP ~ delete _; this() { mP = new .(); } public static int RunAll() { let p = scope Program(); return p.mP.a - 3; } }
}

namespace P9
{
	class Program { struct S { public int a = 3; } S* mP ~ delete _; public static int RunAll() { let p = scope Program(); p.mP = new S(); return p.mP.a - 3; } }
}

namespace P10
{
	class Program { struct S { public int a = 3; } static S* F() { return new .(); } static int G(S* s) { defer delete s; return s.a; } public static int RunAll() { let p = F(); defer delete p; return p.a - 3 + G(new .()) - 3 + G(new .() { a = 4 }) - 4; } }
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
		return 0;
	}
}
