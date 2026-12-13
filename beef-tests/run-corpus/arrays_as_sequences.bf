// expect: 0
// N40: an array given for a sequence, and the parts of Array and List that BeefLinq uses.
using System.Collections;
using System;

namespace P1
{
	static class X { public static int Cnt<TC, TS>(this TC c) where TC : concrete, IEnumerable<TS> { var e = c.GetEnumerator(); int n = 0; while (e.GetNext() case .Ok(let v)) n++; return n; } } class Program { public static int RunAll() { int[] a = scope .(1, 2, 3); int[2] b = .(1, 2); if (a.Cnt() != 3) return 1; if (b.Cnt() != 2) return 2; return 0; } }
}

namespace P2
{
	static class X { public static TS Sm<TC, TS>(this TC c) where TC : concrete, IEnumerable<TS> where TS : operator TS + TS { TS s = default; for (let v in c) s += v; return s; } } class Program { public static int RunAll() { let l = scope List<int>() { 1, 2, 3 }; return l.Sm() - 6; } }
}

namespace P3
{
	static class X { public static TS Sm<TC, TS>(this TC c) where TC : concrete, IEnumerable<TS> where TS : operator TS + TS { TS s = default; for (let v in c) s += v; return s; } public static TS Sm<TE, TS>(this TE c) where TE : concrete, IEnumerator<TS> where TS : operator TS + TS { TS s = default; for (let v in c) s += v; return s; } } class Program { public static int RunAll() { let l = scope List<int>() { 1, 2, 3 }; return l.Sm() - 6; } }
}

namespace P4
{
	static class X { public static TS Ag<TC, TS, TP>(this TC c, TP f) where TC : concrete, IEnumerable<TS> where TP : delegate TS(TS, TS) { TS s = default; for (let v in c) s = f(s, v); return s; } } class Program { public static int RunAll() { let l = scope List<int>() { 1, 2, 3 }; return l.Ag((a, b) => a + b) - 6; } }
}

namespace P5
{
	static class X { public static void Mp<TC, TS, TR>(this TC c, TR lo, TR hi, List<TR> to) where TC : concrete, IEnumerable<TS> where float : operator TS * float { for (let v in c) to.Add(lo); } } class Program { public static int RunAll() { let l = scope List<int>() { 1, 2, 3 }; let o = l.Mp(0f, 1f, .. scope .()); return o.Count - 3; } }
}

namespace P6
{
	static class X { public static int Eq<TC, TD, TS>(this TC c, TD d) where TC : concrete, IEnumerable<TS> where TD : concrete, IEnumerable<TS> { var e = c.GetEnumerator(); var f = d.GetEnumerator(); int n = 0; while (e.GetNext() case .Ok(let v)) n++; while (f.GetNext() case .Ok(let v)) n++; return n; } } class Program { public static int RunAll() { let l = scope List<int>() { 1, 2, 3 }; return l.Eq(int[?](1, 2)) - 5; } }
}

namespace P7
{
	static class X { public static int Eq<TC, TD, TS>(this TC c, TD d) where TC : concrete, IEnumerable<TS> where TD : concrete, IEnumerable<TS> { var e = c.GetEnumerator(); var f = d.GetEnumerator(); int n = 0; while (e.GetNext() case .Ok(let v)) n++; while (f.GetNext() case .Ok(let v)) n++; return n; } } class Program { public static int RunAll() { let l = scope List<int>() { 1, 2, 3 }; return l.Eq(scope int[](1, 2)) - 5; } }
}

namespace P8
{
	static class X { public static int Eq<TC, TD, TS>(this TC c, TD d) where TC : concrete, IEnumerable<TS> where TD : concrete, IEnumerable<TS> { var e = c.GetEnumerator(); var f = d.GetEnumerator(); int n = 0; while (e.GetNext() case .Ok(let v)) n++; while (f.GetNext() case .Ok(let v)) n++; return n; } } class Program { public static int RunAll() { let l = scope List<int>() { 1, 2, 3 }; let a = int[?](1, 2); return l.Eq(a) - 5; } }
}

namespace P9
{
	static class X { public static int Eq<TC, TD, TS>(this TC c, TD d) where TC : concrete, IEnumerable<TS> where TD : concrete, IEnumerable<TS> { var e = c.GetEnumerator(); var f = d.GetEnumerator(); int n = 0; while (e.GetNext() case .Ok(let v)) n++; while (f.GetNext() case .Ok(let v)) n++; return n; } } class Program { public static int RunAll() { let l = scope List<int>() { 1, 2, 3 }; int[2] a = .(1, 2); return l.Eq(a) - 5; } }
}

namespace P10
{
	class Program { public static int RunAll() { int[] a = scope .(1, 2, 3, 4, 5); int[] b = scope int[7]; Array.Copy(a, b, 3); if (b[2] != 3 || b[3] != 0) return 1; Array.Copy(a, 1, b, 4, 2); if (b[4] != 2 || b[5] != 3) return 2; Array.Copy(a, 0, a, 1, 4); if (a[4] != 4 || a[1] != 1) return 3; Array.Clear(a, 1, 2); if (a[1] != 0 || a[3] != 3) return 4; float[] f = scope float[3]; Array.Copy(b, f, 3); if (f[1] != 2) return 5; return 0; } }
}

namespace P11
{
	class Program { public static int RunAll() { int[] a = scope .(1, 3, 5, 7); if (Array.BinarySearch(a, 5) != 2) return 1; if (Array.BinarySearch(a, 4) != ~2) return 2; if (Array.BinarySearch(a, 3, scope (x, y) => x - y) != 1) return 3; Array.Reverse(a, 1, 2); if (a[1] != 5 || a[2] != 3 || a[3] != 7) return 4; if (Array.BinarySearch(a, 2, 2, 7) != 1) return 5; return 0; } }
}

namespace P12
{
	class Program { public static int RunAll() { let l = scope List<int>() { 1, 2, 3, 4, 5, 2 }; if (l.IndexOf(2, 2) != 5 || l.IndexOf(2) != 1) return 1; l.Insert(1, scope int[](7, 8)); if (l.Count != 8 || l[1] != 7 || l[2] != 8 || l[3] != 2 || l[7] != 2) return 2; l.Insert(0, 9); if (l[0] != 9 || l[1] != 1) return 3; l.RemoveRangeFast(0, 2); if (l.Count != 7 || l[0] != 5 || l[1] != 2) return 4; int* p = l.GrowUninitialized(2); p[0] = 40; p[1] = 41; if (l.Back != 41 || l.Count != 9) return 5; l.Set(scope int[](4, 5)); return l.Count - 2 + l[1] - 5; } }
}

namespace P13
{
	struct Dyn<T> { public T[] mPtr; int mLen; int mSize; public this() { mPtr = new T[2]; mLen = 0; mSize = 2; } public void Add(T v) mut { if (mLen + 1 > mSize) { var n = mSize * 2; var dst = new T[n]; Array.Copy(mPtr, dst, mLen); Swap!(mPtr, dst); delete dst; mSize = n; } mPtr[mLen++] = v; } public void Dispose() { delete mPtr; } } class Program { public static int RunAll() { var d = Dyn<int>(); for (int i < 9) d.Add(i); int s = 0; for (int i < 9) s += d.mPtr[i]; d.Dispose(); return s - 36; } }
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
