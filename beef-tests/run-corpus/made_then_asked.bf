// expect: 0
// N40: `scope C().F()`: the object is made, then asked; its members are typed as any other's.
using System.Collections;
using System;

namespace P1
{
	class C { public int mN; public int[] mA = new .(5, 6) ~ delete _; public this(int n = 3) { mN = n; } public int F() { return mN; } public C G(int k) { mN += k; return this; } public uint8 H() => 250; } class Program { public static int RunAll() { int r = scope C().F() + scope C(4).mN + scope C().G(2).F() + scope C().G(1).G(1).mN + scope C().mA[1]; let h = scope C().H(); r += (int)scope C().H() + (h + 5); return r - 3 - 4 - 5 - 5 - 6 - 250 - 255; } }
}

namespace P2
{
	class Program { public static int RunAll() { let s = scope String()..Append("ab")..Append("c"); int n = scope String("abcd").Length; n += scope String()..Append("xy").Length; n += scope String("abc")[1] - 'a'; return s.Length + n - 3 - 4 - 2 - 1; } }
}

namespace P3
{
	class C { public ~this() { sN++; } public static int sN; public int F() => 2; } class Program { static int Q() { return scope C().F(); } public static int RunAll() { for (int i < 3) { int k = scope C().F(); if (k != 2) return 9; } if (C.sN != 3) return 1; Q(); return C.sN - 4; } }
}

namespace P4
{
	class Cm<T> { public T mV; public delegate T(T) mC = new (l) => l ~ delete _; public T P => mV; } class Program { public static int RunAll() { return scope Cm<uint8>().mC(200) - 200 + scope Cm<int>().P; } }
}

namespace P5
{
	struct V { public int x; public this(int a) { x = a; } public int D() => x * 2; } class Program { public static int RunAll() { int a = (new V(3)).D(); return a - 6 + scope V(4).D() - 8 + scope V(1).x - 1; } }
}

namespace P6
{
	class C { public int[] mA = new .(5, 6) ~ delete _; } class Program { public static int RunAll() { int r = scope C().mA[1]; return r - 6; } }
}

namespace P7
{
	class C { public int[] mA = new .(5, 6) ~ delete _; } class Program { public static int RunAll() { int r = (scope C()).mA[1]; return r - 6; } }
}

namespace P8
{
	class C { public List<int> mA = new .() { 5, 6 } ~ delete _; } class Program { public static int RunAll() { int r = scope C().mA[1]; return r - 6; } }
}

namespace P9
{
	class C { public int[3] mA = .(5, 6, 7); } class Program { public static int RunAll() { int r = scope C().mA[1]; return r - 6; } }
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
