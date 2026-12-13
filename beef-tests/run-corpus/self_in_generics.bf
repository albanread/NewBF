// expect: 0
// N40: `new Self()`, `Self.sN` and the static properties of a generic type.
using System.Collections;
using System;

namespace P1
{
	class Set<T> { public List<T> mS = new .() ~ delete _; public static Self Mk(T v) { let r = new Self(); List<T> l = r.mS; l.Add(v); return r; } } class Program { public static int RunAll() { let c = Set<int>.Mk(4); defer delete c; return c.mS.Count - 1; } }
}

namespace P2
{
	class Set<T> { public List<T> mS = new .() ~ delete _; public static Self Mk(T v) { Self r = new Self(); r.mS.Add(v); return r; } } class Program { public static int RunAll() { let c = Set<int>.Mk(4); defer delete c; return c.mS.Count - 1; } }
}

namespace P3
{
	class Set<T> { public List<T> mS = new .() ~ delete _; public void A(T v) { mS.Add(v); } public static Self Mk(T v) { let r = new Self(); r.A(v); return r; } } class Program { public static int RunAll() { let c = Set<int>.Mk(4); defer delete c; return c.mS.Count - 1; } }
}

namespace P4
{
	class Set { public List<int> mS = new .() ~ delete _; public static Self Mk(int v) { let r = new Self(); r.mS.Add(v); return r; } } class Program { public static int RunAll() { let c = Set.Mk(4); defer delete c; return c.mS.Count - 1; } }
}

namespace P5
{
	struct V<T> { public T x; public this(T v) { x = v; } public static Self Mk(T v) { return Self(v); } public static Self Mk2(T v) { let r = Self(v); return r; } public static int C => 4; public static int sN = 5; public static int D() { return Self.C + Self.sN + sizeof(Self); } public static List<Self> L() => new List<Self>() { .(default) }; } class Program { public static int RunAll() { let l = V<int>.L(); defer delete l; return V<int>.Mk(4).x - 4 + V<int>.Mk2(3).x - 3 + V<int>.D() - 17 + l.Count - 1; } }
}

namespace P6
{
	class N<T> { public T mV; public Self mNext; public Self Add(T v) { let n = new Self() { mV = v }; mNext = n; return n; } public static void Free(Self n) { if (n == null) return; Free(n.mNext); delete n; } } class Program { public static int RunAll() { let a = new N<int>(); a.Add(3).Add(4); let r = a.mNext.mNext.mV - 4; N<int>.Free(a); return r; } }
}

namespace P7
{
	struct V<T> { public T x; public static int C => 4; public static int sN = 5; public static int D() { return V<T>.sN; } } class Program { public static int RunAll() { return V<int>.D() - 5; } }
}

namespace P8
{
	struct V<T> { public T x; public static int C => 4; public static int D() { return V<T>.C; } } class Program { public static int RunAll() { return V<int>.D() - 4; } }
}

namespace P9
{
	struct V<T> { public T x; public static int D() { return sizeof(Self); } } class Program { public static int RunAll() { return V<int>.D() - 8; } }
}

namespace P10
{
	struct V<T> { public T x; public static int D() { return sizeof(V<T>) + strideof(Self) + alignof(Self) + typeof(Self).Size; } } class Program { public static int RunAll() { return V<int>.D() - 32; } }
}

namespace P11
{
	struct V<T> { public T x; public static int C => 4; } class Program { public static int RunAll() { return V<int>.C - 4; } }
}

namespace P12
{
	class V<T> { static int sN; public static int C { get { return sN; } set { sN = value; } } public static int P { get; set; } public static void R() { C = 3; C += 1; V<T>.C++; V<T>.P = 7; P--; } } class Program { public static int RunAll() { V<int>.R(); V<int>.C += 2; V<float>.C = 1; V<int>.P++; return V<int>.C - 7 + V<float>.C - 1 + V<int>.P - 7; } }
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
		return 0;
	}
}
