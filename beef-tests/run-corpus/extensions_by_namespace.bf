// expect: 0
// N40: extension methods of one name in several namespaces: those of the
// namespaces around are meant.
using System;
using System.Collections;

namespace A
{
	static class X
	{
		public static int Sm<T>(this T v) where T : concrete, IEnumerable<int> { int s = 0; for (let e in v) s += e; return s; }
		public static int Two(this List<int> v) => v.Count;
	}
	class Z
	{
		public static int Q() { int[] a = scope .(1, 2); return a.Sm(); }
		public static int R() { let a = scope List<int>() { 1, 2 }; return a.Sm() + a.Two(); }
	}
}

namespace B
{
	static class X
	{
		public static int Sm<T>(this T v) where T : concrete, IEnumerable<int> { int s = 100; for (let e in v) s += e; return s; }
		public static int Two(this List<int> v) => v.Count * 2;
	}
	class Z
	{
		public static int Q() { int[] a = scope .(1, 2); return a.Sm(); }
		public static int R() { let a = scope List<int>() { 1, 2 }; return a.Sm() + a.Two(); }
	}
}

namespace C
{
	using B;
	class Z
	{
		public static int R() { let a = scope List<int>() { 1, 2 }; return a.Sm(); }
	}
}

class Program
{
	public static int Main()
	{
		if (A.Z.Q() != 3 || A.Z.R() != 5) return 1;
		if (B.Z.Q() != 103 || B.Z.R() != 107) return 2;
		if (C.Z.R() != 103) return 3;
		return 0;
	}
}
