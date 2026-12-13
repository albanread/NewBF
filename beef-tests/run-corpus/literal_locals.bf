// expect: 0
// a local made from a string literal is a String
using System.Collections;
using System;

namespace P1
{
	class Program { public static int RunAll() { let s = "abcd"; return s.Length - 4; } }
}

namespace P2
{
	class Program { public static int RunAll() { let s = "abcd"; return s.Ptr[0] - 'a'; } }
}

namespace P3
{
	class Program { public static int RunAll() { let s = (String)"abcd"; let q = (void*)s.Ptr; return ((char8*)q)[0] - 'a'; } }
}

namespace P4
{
	class Program { public static int RunAll() { let s = "abcd"; return s.Contains("b") && s[1] == 'b' && s.IndexOf('c') == 2 && s.StartsWith("ab") && s.Substring(2) == "cd" ? 0 : 1; } }
}

namespace P5
{
	class Program { public static int RunAll() { let s = true ? "abcd" : "x"; return s.Length - 4; } }
}

namespace P6
{
	class Program { static T Id<T>(T v) => v; public static int RunAll() { let s = Id("abcd"); var r = Id("abc"); r = "x"; return s.Length - 4 + r.Length - 1; } }
}

namespace P7
{
	class Program { static int H(Span<uint8> d, int k = 0) => d.Length + k; public static int RunAll() { let s = "abcd"; return H(.((uint8*)s.Ptr, s.Length), 7) - 11; } }
}

namespace P8
{
	class Program { public static int RunAll() { var s = "a"; for (int i < 3) { let t = i % 2 == 0 ? "xx" : "yyy"; s = t; } String z = null; let n = z ?? "zz"; let u = "a" + "b"; let p = ("abc", 3); let l = scope List<String>(); l.Add(s); return s.Length - 2 + n.Length - 2 + u.Length - 2 + p.0.Length - 3 + l[0].Length - 2; } }
}

namespace P9
{
	class Program { const char8* cA = "abc"; static let sS = "abcd"; const let cC = "xyz"; public static int RunAll() { const let q = "zz"; return cA[1] - 'b' + sS.Length - 4 + cC.Length - 3 + q.Length - 2; } }
}

namespace P10
{
	class Program { public static int RunAll() { String z = null; let n = z ?? "zz"; return n.Length - 2; } }
}

namespace P11
{
	class Program { public static int RunAll() { let n = "a" + "b"; return n.Length - 2; } }
}

namespace P12
{
	class Program { public static int RunAll() { let p = ("abc", 3); return p.0.Length - 3; } }
}

namespace P13
{
	class Program { static int Over(StringView a) => 3; static int Over(Object a) => 4; static int Over(int[] a) => 5; public static int RunAll() { String s = "a"; return Over("s") - 3 + Over(scope Program()) - 4 + Over(scope int[1]) - 5 + Over(s) - 3; } }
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
		return 0;
	}
}
