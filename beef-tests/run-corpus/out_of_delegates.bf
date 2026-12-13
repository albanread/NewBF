// expect: 0
// let and var arguments of delegates; StringView's constructors
using System.Collections;
using System;

namespace P1
{
	class Program { delegate bool Rule(StringView s, out int used); static bool D(StringView s, out int used) { used = s.Length; return true; } public static int RunAll() { let l = scope List<Rule>(); l.Add(scope => D); for (let r in l) if (r("ab", let n)) return n - 2; return 1; } }
}

namespace P2
{
	class Program { delegate bool Rule(StringView s, out int used); static bool D(StringView s, out int used) { used = s.Length; return true; } public static int RunAll() { let l = scope Dictionary<int, Rule>(); l[0] = scope => D; for (let (k, r) in l) if (r("ab", let n)) return n - 2; return 1; } }
}

namespace P3
{
	class Program { delegate bool Rule(StringView s, out int used); static bool D(StringView s, out int used) { used = s.Length; return true; } public static int RunAll() { Rule r = scope => D; if (r("ab", let n)) return n - 2; return 1; } }
}

namespace P4
{
	class Program { delegate bool Rule(StringView s, out int used); static bool D(StringView s, out int used) { used = s.Length; return true; } public static int RunAll() { let l = scope Dictionary<int, Rule>(); l[0] = scope => D; for (let kv in l) if (kv.value("ab", let n)) return n - 2; return 1; } }
}

namespace P5
{
	class Program { delegate bool Rule(StringView s, out int used); static bool D(StringView s, out int used) { used = s.Length; return true; } public static int RunAll() { let l = scope Dictionary<int, Rule>(); l[0] = scope => D; for (let (k, r) in l) { r("ab", var n); return n - 2; } return 1; } }
}

namespace P6
{
	class Program { static int D(StringView s, out int used) { used = s.Length; return 1; } public static int RunAll() { function int(StringView, out int) f = => D; f("ab", let n); return n - 2; } }
}

namespace P7
{
	class Program { static void L(StringView s) { } public static int RunAll() { StringView a = "hello"; let b = StringView(a); let c = StringView(a, 2); let d = StringView(a, 1, 2); char8[] e = scope .('x', 'y', 'z'); let f = StringView(e, 1, 2); StringView g = .(a, 3); char8* p = "abc"; let h = StringView(p); uint8[2] u = .(65, 66); let k = StringView(Span<uint8>(&u, 2)); return b.Length - 5 + c.Length - 3 + (d == "el" && f == "yz" && g == "lo" && h == "abc" && k == "AB" ? 0 : 1); } }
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
