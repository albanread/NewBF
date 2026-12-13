// expect: 0
// N40: the static fields and constants of two classes of one name in two namespaces.
using System.Collections;
using System;

namespace P1
{
	namespace P1 { class Log { public static int sN = 5; public static int P => 5; public const int C = 5; public enum K { A = 5 } public struct In { public int mV = 5; public static int sI = 5; } public static int[2] sA = .(5, 5); public static String sS = "five"; } } namespace P4 { class Log { public static int sN = 7; public static int P => 7; public const int C = 7; public enum K { A = 7 } public struct In { public int mV = 7; public static int sI = 7; } public static int[2] sA = .(7, 7); public static String sS = "seven"; } class Q { public static bool RunAll() { int[Log.C] a = default; Log.In i = .(); Log.K k = .A; int c = 0; switch (7) { case Log.C: c = 7; default: } Log.sN++; Log.sA[1]++; return Log.sN == 8 && P1.Log.sN == 5 && a.Count == 7 && i.mV == 7 && (int)k == 7 && (int)Log.K.A == 7 && c == 7 && Log.In.sI == 7 && Log.sA[1] == 8 && P1.Log.sA[1] == 5 && Log.sS == "seven" && Log.sS.Length == 5 && P1.Log.C == 5 && P1.Log.In.sI == 5; } } } class Program { public static int RunAll() => P4.Q.RunAll() ? 0 : 1; }
}

namespace P2
{
	namespace A { class Cfg { public static int sN = 1; public const int cMax = 3; public static int Get() => sN; } class UseA { public static int F() { Cfg.sN += 10; return Cfg.sN * 100 + Cfg.cMax; } } } namespace B { class Cfg { public static int sN = 2; public const int cMax = 4; public static int Get() => sN; } class UseB : Cfg { public static int F() { Cfg.sN += 10; sN++; int* p = &Cfg.sN; *p += 1; ref int r = ref Cfg.sN; r++; return Cfg.sN * 100 + Cfg.cMax + Get() * 100000; } } } class Program { public static int RunAll() { if (A.UseA.F() != 1103) return 1; return B.UseB.F() == 1501504 ? 0 : 2; } }
}

namespace P3
{
	namespace A { class T { public static delegate int(int) sF ~ delete _; public static List<int> sL = new .() ~ delete _; public static (int, int) sP = (1, 2); public static int? sQ; } } namespace B { using P3.A; class T { public static delegate int(int) sF ~ delete _; public static List<int> sL = new .() ~ delete _; public static (int, int) sP = (3, 4); public static int? sQ; } class U { public static int F() { T.sF = new (x) => x * 2; T.sL.Add(5); T.sL.Add(6); T.sQ = 3; T.sP.0 = 9; int s = 0; for (let v in T.sL) s += v; return T.sF(4) + T.sL.Count + T.sL[1] + T.sP.0 + T.sQ.Value + s + (A.T.sL.Count == 0 && A.T.sF == null && A.T.sP.0 == 1 ? 0 : 100); } } } class Program { public static int RunAll() => B.U.F() - 39; }
}

namespace P4
{
	namespace Ui { class Style { public static uint32 sCol = 1; } } class Style { public static uint32 sCol = 2; } namespace Doc { class Style { public static uint32 sCol = 3; } class W { public static uint32 F() => Style.sCol * 100 + 20 + Ui.Style.sCol; } } class Program { public static int RunAll() => Doc.W.F() == 321 && Style.sCol == 2 ? 0 : 1; }
}

namespace P5
{
	namespace A { struct V { public int x; public static readonly V Zero = .() { x = 1 }; public static V One => .() { x = 10 }; public static V Make(int n) => .() { x = n }; } } namespace B { struct V { public int x; public static readonly V Zero = .() { x = 2 }; public static V One => .() { x = 20 }; public static V Make(int n) => .() { x = n * 2 }; } class U { public static int F() { V a = V.Zero; V b = .One; V c = .Make(3); V d = .Zero; return a.x + b.x + c.x + d.x; } } } namespace C { using P5.B; class U { public static int F() { V a = .Zero; return a.x + V.One.x; } } } class Program { public static int RunAll() => B.U.F() - 30 + C.U.F() - 22; }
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
