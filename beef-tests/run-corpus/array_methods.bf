// expect: 0
// what an array does itself; upstream's constructors of String
using System;

namespace P1
{
	class Program { public static int RunAll() { let a = scope int[](1, 2, 3); return a.IndexOf(2) - 1; } }
}

namespace P2
{
	class Program { public static int RunAll() { let a = scope int[](1, 2, 3); return a.Contains(2) ? 0 : 1; } }
}

namespace P3
{
	class Program { public static int RunAll() { let a = scope int[](1, 2, 3); a.SetAll(4); return a[1] - 4; } }
}

namespace P4
{
	class Program { public static int RunAll() { let a = scope int[](1, 2, 3); let b = scope int[3]; a.CopyTo(b); return b[1] - 2; } }
}

namespace P5
{
	class Program { public static int RunAll() { let a = scope int[](1, 2, 3); let b = scope int[3]; a.CopyTo(b, 1, 0, 2); return b[1] - 3; } }
}

namespace P6
{
	class Program { public static int RunAll() { char8[8] b = default; b[0] = 'a'; let s = scope String((char8*)&b, 5); return s.Length - 5; } }
}

namespace P7
{
	class Program { public static int RunAll() { char8[8] b = default; b[0] = 'a'; char8* p = &b; let s = new String(p, 5); defer delete s; let t = scope String(scope char8[](' ', 'b'), 1, 1); let u = scope String('x', 3); let v = scope String("abcd", 1, 2); let w = scope String(StringView("abc"), 1); return s.Length - 5 + t.Length - 1 + u.Length - 3 + v.Length - 2 + w.Length - 2; } }
}

namespace P8
{
	class Program { public static int RunAll() { let a = scope int[](1, 2, 3); Array.Clear(a, 0, 2); Array.Reverse(a); let p = a.Ptr; let c = a.CArray(); return a[0] - 3 + p[0] - c[0]; } }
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
