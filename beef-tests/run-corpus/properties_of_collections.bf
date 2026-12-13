// expect: 0
// N40: `Items[0].mX = 1` of a property changes the item (it changed a copy in a constructor); arrays as properties.
using System.Collections;
using System;

namespace P1
{
	class C { public int[] A { get; set; } = new .(1, 2) ~ delete _; public int[] mB { get; private set; } ~ DeleteAndNullify!(_); public this() { mB = new int[4]; mB[2] = 5; } } class Program { public static int RunAll() { let c = scope C(); let a = c.A; return a[1] + c.A[0] + c.mB[2] + c.A.Count - 10; } }
}

namespace P2
{
	class B { public int[] mA ~ delete _; } class D : B { public this() { mA = new int[3]; } public void Z() { delete mA; mA = new int[2]; DeleteAndNullify!(mA); } } class Program { public static int RunAll() { let c = scope D(); c.Z(); c.mA = new int[1]; return c.mA.Count - 1; } }
}

namespace P3
{
	class C { public int[] P { get; set; } ~ delete _; public int* Q { get => &P[0]; } public this() { P = new int[4]; this.P[1] = 3; P[2] += 4; Q[0] = 1; P[3]++; } } class Program { public static int RunAll() { let c = scope C(); c.P[1] += 2; c.Q[1]++; int s = 0; for (let v in c.P) s += v; for (int i < c.P.Count) s += c.P[i]; return s - 24; } }
}

namespace P4
{
	struct S { public int x; } class C { public S[] P { get; set; } ~ delete _; public List<S> L { get; } = new .() ~ delete _; public this() { P = new S[4]; P[1].x = 3; L.Add(S() { x = 2 }); L[0].x = 7; } } class Program { public static int RunAll() { let c = scope C(); c.P[1].x++; c.L[0].x++; return c.P[1].x + c.L[0].x - 12; } }
}

namespace P5
{
	struct S { public int x; } class C { public List<S> L { get; } = new .() ~ delete _; public this() { L.Add(S() { x = 2 }); L[0].x = 7; } } class Program { public static int RunAll() { let c = scope C(); return c.L[0].x - 7; } }
}

namespace P6
{
	struct S { public int x; } class C { public List<S> L { get; } = new .() ~ delete _; public this() { L.Add(S() { x = 2 }); L[0].x++; this.L[0].x++; } } class Program { public static int RunAll() { let c = scope C(); return c.L[0].x - 4; } }
}

namespace P7
{
	struct S { public int x; } class C { public List<S> L { get; } = new .() ~ delete _; public this() { L.Add(S() { x = 2 }); } } class Program { public static int RunAll() { let c = scope C(); c.L[0].x = 7; return c.L[0].x - 7; } }
}

namespace P8
{
	struct S { public int x; } class C { public List<S> L = new .() ~ delete _; public this() { L.Add(S() { x = 2 }); L[0].x = 7; } } class Program { public static int RunAll() { let c = scope C(); return c.L[0].x - 7; } }
}

namespace P9
{
	struct S { public int x; } class C { List<S> mL = new .() ~ delete _; public List<S> L => mL; public static List<S> G { get; set; } public this() { L.Add(S() { x = 2 }); L[0].x = 7; G = L; G[0].x = 8; } } class Program { public static int RunAll() { let c = scope C(); return c.L[0].x - 8; } }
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
		return 0;
	}
}
