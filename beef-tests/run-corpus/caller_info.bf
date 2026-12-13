// expect: 0
// N40: Compiler.CallerLineNum and its like as defaults; array.GetEnumerator().
using System;

namespace P1
{
	static class Log { public static int sN; public static void E(StringView s, int l = Compiler.CallerLineNum) { sN += l > 0 ? 10 : 0; } } class Program { public static int RunAll() { Log.E("x"); return Log.sN - 10; } }
}

namespace P2
{
	static class Log { public static int sN; public static void E(StringView s, String f = Compiler.CallerFilePath) { sN += f.Length > 0 ? 10 : 0; } } class Program { public static int RunAll() { Log.E("x"); return Log.sN - 10; } }
}

namespace P3
{
	static class Log { public static int sN; public static void E(String f = Compiler.CallerFilePath, int l = Compiler.CallerLineNum) { sN += l > 0 ? 10 : 0; } } class Program { public static int RunAll() { Log.E(); return Log.sN - 10; } }
}

namespace P4
{
	static class Log { public static int sN; public static void E(StringView f = "ab", int l = 3) { sN += l + f.Length; } } class Program { public static int RunAll() { Log.E(); Log.E("abcd"); return Log.sN - 12; } }
}

namespace P5
{
	class Log { public static int sN; public static void E(int s, String f = Compiler.CallerFilePath, int l = Compiler.CallerLineNum, String m = Compiler.CallerMemberName) { sN += l > 0 ? 10 : 0; if (m == "") sN++; } } class Program { public static int RunAll() { Log.E(1); return Log.sN - 10; } }
}

namespace P6
{
	class Program { public static int RunAll() { String[] p = scope .("a", "b"); let j = scope String(); j.Join(", ", p); if (j != "a, b") return 5; return 0; } }
}

namespace P7
{
	class Program { public static int RunAll() { int[] p = scope .(1, 2); var e = p.GetEnumerator(); int s = 0; while (e.GetNext() case .Ok(let v)) s += v; for (let v in p.GetEnumerator()) s += v; return s - 6; } }
}

namespace P8
{
	class Program { static String sL = new .() ~ delete _; static int Q(int v) => v; static void Chk(bool b, String e = Compiler.CallerExpression[0], String m = Compiler.CallerMemberName, String f = Compiler.CallerFileName, int l = Compiler.CallerLineNum, String t = Compiler.CallerTypeName) { sL.AppendF("{}|{}|{}|{};", e, m, l, t); if (!f.EndsWith(".bf")) sL.Append("BAD"); } static void Other() { Chk(Q(1) == 1); } public static int RunAll() { Chk(Q(2) + Q(3) == 5); Other(); return sL.StartsWith("Q(2) + Q(3) == 5|") && sL.Contains(";Q(1) == 1|Other|") && sL.EndsWith("Program;") ? 0 : 1; } }
}

namespace P9
{
	class Program { public static int RunAll() { int[3] p = .(1, 2, 3); var e = p.GetEnumerator(); int s = 0; while (e.GetNext() case .Ok(let v)) s += v; String[] n = scope .("a", "bc"); for (let v in n.GetEnumerator()) s += v.Length; return s - 9; } }
}

namespace P10
{
	class T { public int mL; public this(int l = Compiler.CallerLineNum) { mL = l; } } class Program { static int W(int a, int l = Compiler.CallerLineNum) => a * 1000 + l; public static int RunAll_() { let t = scope T(); let u = scope T(5); return u.mL - 5 + W(2) - W(W(2)) + W(2) * 1000 - 2000; } public static int RunAll() { let t = scope T(); return t.mL > 0 && W(1) - 1000 == t.mL ? 0 : 1; } }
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
