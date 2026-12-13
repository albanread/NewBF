// expect: 0
// parameters left out after an argument that takes its type from its own
using System;

namespace P1
{
	class Program { static int H(Span<uint8> d, int k = 5) => d.Length + k; static int G(Span<uint8> d, params int[] r) => d.Length + r.Count; public static int RunAll() { uint8[4] a = default; return H(.(&a, 4)) - 9 + G(.(&a, 4)) - 4 + G(.(&a, 4), 1, 2) - 6; } }
}

namespace P2
{
	class P2 { public int H(Span<uint8> d, int k = 5, int j = 6) => d.Length + k + j; } class Program { public static int RunAll() { uint8[4] a = default; let p = scope P2(); return p.H(.(&a, 4)) - 15 + p.H(.(&a, 4), 1) - 11; } }
}

class Program
{
	public static int Main()
	{
		if (P1.Program.RunAll() != 0) { Console.WriteLine("P1: {}", P1.Program.RunAll()); return 1; }
		if (P2.Program.RunAll() != 0) { Console.WriteLine("P2: {}", P2.Program.RunAll()); return 2; }
		return 0;
	}
}
