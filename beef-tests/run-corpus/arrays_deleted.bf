// expect: 0
// N40: an array's variable or field given to a mixin that assigns it is still an array.
using System;

namespace P1
{
	class Program { public static int RunAll() { var a = new (int x, int y)[4]; a[0] = (1, 2); a[3] = (7, 8); var b = new (int x, int y)[6]; Array.Copy(a, b, 4); int r = b[3].y + b[0].x - 9; b[5] = (3, 3); delete a; delete b; return r; } }
}

namespace P2
{
	struct Dy<T> { public T[] mPtr = default; public int mN; public this() { this.mPtr = new T[4]; mN = 0; } public void Add(T v) mut { mPtr[mN++] = v; } } class Program { public static int RunAll() { var a = Dy<(int x, int y)>(); a.Add((1, 2)); a.Add((1, 2)); a.Add((1, 2)); a.Add((1, 7)); int r = a.mPtr[3].y - 7 + a.mPtr.Count - 4; delete a.mPtr; return r; } }
}

namespace P3
{
	struct Dy<T> { public T[] mPtr = default; public this() { this.mPtr = new T[4]; } public void G() mut { var d = new T[6]; Swap!(mPtr, d); delete d; } } class Program { public static int RunAll() { var a = Dy<(int x, int y)>(); a.G(); int r = a.mPtr.Count - 6; delete a.mPtr; return r; } }
}

namespace P4
{
	struct Dy<T> { public T[] mPtr = default; public this() { this.mPtr = new T[4]; } public void G() mut { var d = new T[6]; Array.Copy(mPtr, d, 4); delete mPtr; mPtr = d; } } class Program { public static int RunAll() { var a = Dy<(int x, int y)>(); a.G(); int r = a.mPtr.Count - 6; delete a.mPtr; return r; } }
}

namespace P5
{
	struct Dy<T> { public T[] mPtr = default; public this() { this.mPtr = new T[4]; } public void G() mut { var d = new T[6]; delete mPtr; mPtr = d; } public void Dispose() mut { DeleteAndNullify!(mPtr); mPtr = null; } } class Program { public static int RunAll() { var a = Dy<(int x, int y)>(); a.G(); int r = a.mPtr.Count - 6; a.Dispose(); return r; } }
}

namespace P6
{
	struct Dy<T> { public T[] mPtr = default; public this() { this.mPtr = new T[4]; } public void Dispose() mut { DeleteAndNullify!(mPtr); } } class Program { public static int RunAll() { var a = Dy<(int x, int y)>(); a.Dispose(); return 0; } }
}

namespace P7
{
	struct Dy<T> { public T[] mPtr = default; public this() { this.mPtr = new T[4]; } public void Dispose() mut { DeleteAndNullify!(mPtr); } } class Program { public static int RunAll() { var a = Dy<int>(); a.Dispose(); return 0; } }
}

namespace P8
{
	struct Dy<T> { public T[] mPtr = default; public this() { this.mPtr = new T[4]; } public void Dispose() mut { delete mPtr; } } class Program { public static int RunAll() { var a = Dy<(int x, int y)>(); a.Dispose(); return 0; } }
}

namespace P9
{
	class Program { public static int RunAll() { (int, int)[] a = new (int, int)[4]; DeleteAndNullify!(a); return 0; } }
}

namespace P10
{
	struct Dy { public int[] mPtr = default; public this() { this.mPtr = new int[4]; } public void Dispose() mut { DeleteAndNullify!(mPtr); } } class Program { public static int RunAll() { var a = Dy(); a.Dispose(); return 0; } }
}

namespace P11
{
	class C { int[] mA = new int[3] ~ DeleteAndNullify!(_); String[] mS = new String[2] ~ DeleteContainerAndItems!(_); public this() { mS[0] = new .("a"); mS[1] = new .("b"); } public void Re() { DeleteAndNullify!(mA); mA = new int[9]; mA[8] = 3; var b = new int[2]; Swap!(mA, b); delete b; } public int N => mA.Count; } class Program { public static int RunAll() { let c = scope C(); c.Re(); int[] a = new int[4]; int[] b = new int[5]; Swap!(a, b); int r = a.Count * 10 + b.Count; delete a; DeleteAndNullify!(b); return r - 54 + c.N - 2 + (b == null ? 0 : 1); } }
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
		return 0;
	}
}
