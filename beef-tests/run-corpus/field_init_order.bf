// expect: 0
// N40: fields and properties are set in the order they are written, also in extensions.
using System.Collections;
using System;

namespace P1
{
	class P { public int A { get; set; } = 3; public int B = A + 1; public int C = B + 1; }
	class Program {
		public static int RunAll() { let p = scope P(); Console.WriteLine("{} {} {}", p.A, p.B, p.C); return 0; } }
}

namespace P2
{
	class P { public int B = A + 1; public int A = 3; }
	class Program {
		public static int RunAll() { let p = scope P(); return p.B-1; } }
}

namespace P3
{
	class P { public int A { get; set; } = 3; }
	extension P { public int B { get; set; } = 4; public int C = B + 1; }
	class Program {
		public static int RunAll() { let p = scope P(); Console.WriteLine("{} {} {}", p.A, p.B, p.C); return 0; } }
}

namespace P4
{
	struct P { public int A { get; set; } = 3; public int B = A + 1; this { C = B * 2; } public int C; public this() { } }
	class Program {
		public static int RunAll() { let p = P(); Console.WriteLine("{} {} {}", p.A, p.B, p.C); return 0; } }
}

namespace P5
{
	class P73<T> { public int A { get; set; } = 3; public int B = A + 1; public List<T> L = new .() ~ delete _; public int D = L.Count + B;  }
	class Program {
		public static int RunAll() { let p = scope P73<int>(); Console.WriteLine("{} {} {}", p.A, p.B, p.D); return 0; } }
}

namespace P6
{
	class P { public int A { get; set; } = 3; }
	extension P { public int B { get; set; } = 4; public int C; this { C = 7; } }
	class Program {
		public static int RunAll() { let p = scope P(); Console.WriteLine("{} {} {}", p.A, p.B, p.C); return 0; } }
}

namespace P7
{
	class P75<T> { public int A { get; set; } = 3; }
	extension P75<T> { public int B { get; set; } = 4; public int C; this { C = 7; } }
	class Program {
		public static int RunAll() { let p = scope P75<int>(); Console.WriteLine("{} {} {}", p.A, p.B, p.C); return 0; } }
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
		return 0;
	}
}
