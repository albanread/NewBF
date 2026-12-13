// expect: 0
// N40: in `a?.b.c` nothing after the `?.` is asked where `a` is null; what it gives of a value type is a `T?`.
using System;

namespace P1
{
	struct P { public int x = 5; public int G() => x; public this() {} } class N { public P mP = .(); public String S = "a"; } class Program { public static int RunAll() { N a = scope N(); N z = null; int? k = a?.mP.x; if (k.Value != 5) return 1; int? m = z?.mP.x; if (m.HasValue) return 7; return 0; } }
}

namespace P2
{
	struct P { public int x = 5; public int G() => x; public this() {} } class N { public P mP = .(); public String S = "a"; } class Program { public static int RunAll() { N a = scope N(); N z = null; int? k = a?.mP?.x; if (k.Value != 5) return 1; int? m = z?.mP?.x; if (m.HasValue) return 7; return 0; } }
}

namespace P3
{
	struct P { public int x = 5; public int G() => x; public this() {} } class N { public P mP = .(); public String S = "a"; } class Program { public static int RunAll() { N a = scope N(); N z = null; int? k = a?.mP.G(); if (k.Value != 5) return 1; int? m = z?.mP.G(); if (m.HasValue) return 7; return 0; } }
}

namespace P4
{
	struct P { public int x = 5; public int G() => x; public this() {} } class N { public P mP = .(); public String S = "a"; } class Program { public static int RunAll() { N a = scope N(); N z = null; int? k = a?.mP?.G(); if (k.Value != 5) return 1; int? m = z?.mP?.G(); if (m.HasValue) return 7; return 0; } }
}

namespace P5
{
	class N { public String S = "a"; } class Program { public static int RunAll() { N a = scope N(); N z = null; let k = a?.S?.Length; if (k.Value != 1) return 1; let m = z?.S?.Length; if (m.HasValue) return 7; return 0; } }
}

namespace P6
{
	class N { public String S = "a"; } class Program { public static int RunAll() { N a = scope N(); N z = null; let k = (int?)(a?.S?.Length); if (k.Value != 1) return 1; let m = (int?)(z?.S?.Length); if (m.HasValue) return 7; return 0; } }
}

namespace P7
{
	class N { public N mN; public int mV = 3; public void Set(int v) { mV = v; } } class Program { public static int RunAll() { N a = scope N(); a.mN = scope N(); N z = null; z?.mN.Set(5); a?.mN.Set(6); if (a.mN.mV != 6) return 1; z?.mN.mV = 4; a?.mN.mV = 8; return a.mN.mV - 8; } }
}

namespace P8
{
	class N { public int? mQ = 4; public StringView V => "abc"; public (int, int) T() => (1, 2); } class Program { public static int RunAll() { N a = scope N(); N z = null; let q = a?.mQ; if (q.Value != 4) return 1; let r = z?.mQ; if (r.HasValue) return 2; let v = a?.V.Length; if (v != 3) return 3; let t = a?.T(); if (t.Value.1 != 2) return 4; if (z?.T() != null) return 5; return 0; } }
}

namespace P9
{
	class N { public int mV = 3; public int K() => 4; } class Program { public static int RunAll() { N a = scope N(); N z = null; if (a?.mV == 3) { } else return 2; if (a?.K() == 4) return 0; return 3; } }
}

namespace P10
{
	class N { public int mV = 3; public int K() => 4; } class Program { public static int RunAll() { N a = scope N(); N z = null; if (z?.mV == null) { } else return 2; return 0; } }
}

namespace P11
{
	class N { public int mV = 3; public int K() => 4; } class Program { public static int RunAll() { N a = scope N(); N z = null; if (!(z?.K() > 3)) { } else return 2; if (!(a?.K() > 3)) return 4; return 0; } }
}

namespace P12
{
	class N { public int mV = 3; public String S = "a"; } class Program { public static int RunAll() { N a = scope N(); N z = null; if (a?.S.Length != 1) return 2; let l = a?.S.Length; if (l.HasValue == false) return 6; return 0; } }
}

namespace P13
{
	class N { public int mV = 3; public N mN; public int K() => 4; } class Program { public static int RunAll() { N a = scope N(); a.mN = a; let q = a?.mN.mV; int? m = a?.mN?.K(); if (q.Value != 3) return 1; if (m.Value != 4) return 2; return 0; } }
}

namespace P14
{
	class N { public int mV = 3; public N mN; public int? Q() => null; } class Program { public static int RunAll() { N a = scope N(); a.mN = a; int? h = a?.Q(); if (h.HasValue) return 4; a?.mN.mV++; return a.mV - 4; } }
}

namespace P15
{
	class N { public N mN; public int mV = 3; public void Set(int v) { mV = v; } } class Program { public static int RunAll() { N a = scope N(); a.mN = scope N(); N z = null; z?.mN.Set(5); a?.mN.Set(6); if (a.mN.mV != 6) return 1; return 0; } }
}

namespace P16
{
	class N { public N mN; public int mV = 3; } class Program { public static int RunAll() { N a = scope N(); a.mN = scope N(); N z = null; z?.mN.mV = 4; a?.mN.mV = 8; return a.mN.mV - 8; } }
}

namespace P17
{
	class N { public N mN; public int mV = 3; } class Program { public static int RunAll() { N a = scope N(); a.mN = scope N(); N z = null; z?.mN?.mV = 4; a?.mN?.mV = 8; return a.mN.mV - 8; } }
}

namespace P18
{
	class N { public N mN; public int mV = 3; } class Program { public static int RunAll() { N a = scope N(); a.mN = scope N(); N z = null; z?.mV = 4; a?.mV = 8; z?.mV++; a?.mV++; ++a?.mV; z?.mV--; return a.mV - 10; } }
}

namespace P19
{
	class N { public N mN; public int mV = 3; } class Program { public static int RunAll() { N a = scope N(); a.mN = scope N(); N z = null; z?.mN.mV += 4; a?.mN.mV += 8; return a.mN.mV - 11; } }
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
		if (P16.Program.RunAll() != 0) { Console.WriteLine("P16: {}", P16.Program.RunAll()); return 16; }
		if (P17.Program.RunAll() != 0) { Console.WriteLine("P17: {}", P17.Program.RunAll()); return 17; }
		if (P18.Program.RunAll() != 0) { Console.WriteLine("P18: {}", P18.Program.RunAll()); return 18; }
		if (P19.Program.RunAll() != 0) { Console.WriteLine("P19: {}", P19.Program.RunAll()); return 19; }
		return 0;
	}
}
