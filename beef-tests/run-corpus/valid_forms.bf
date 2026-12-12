// expect: 0
// N40: forms that were refused, or answered wrongly.
using System.Collections;
using System;

namespace P1
{
	class It { public static int sN; public ~this() { sN++; } }
	class Program
	{
		It[] mIts = new .(new It(), new It()) ~ DeleteContainerAndItems!(_);
		public static int Run()
		{
			String[] a = new String[](new String("x"), new String("y"), null);
			DeleteContainerAndItems!(a);
			It[] b = new It[2]; b[0] = new It();
			DeleteContainerAndItems!(b);
			if (It.sN != 1) return 1;
			List<It> l = new .() { new It() };
			DeleteContainerAndItems!(l);
			{ let p = scope Program(); }
			if (It.sN != 4) return 2;
			let d = new Dictionary<int, It>(); d[1] = new It();
			DeleteDictionaryAndValues!(d);
			if (It.sN != 5) return 3;
			It[] c = scope .(new It(), new It());
			ClearAndDeleteItems!(scope List<It>() { new It() });
			DeleteAndNullify!(c[0]);
			if (c[0] != null || It.sN != 7) return 4;
			delete c[1];
			return 0;
		}
	}
}

namespace P2
{
	struct P { public int32 a, b; }
	class Program
	{
		[Comptime] static int Count<T>() { return sizeof(T); }
		[Comptime] static int Mul<T>(int n) { int r = 0; for (int i < n) r += sizeof(T); return r; }
		[Comptime] static T Same<T>(T v) => v;
		static int Sz<T>() => Count<T>() + 1;
		const int cN = Count<int32>();
		public static int Run()
		{
			if (Count<int32>() != 4 || Count<P>() != 8) return 1;
			if (Mul<int16>(3) != 6) return 2;
			if (Same(7) != 7) return 3;
			if (Sz<int64>() != 9) return 4;
			if (cN != 4) return 5;
			return 0;
		}
	}
}

namespace P3
{
	function int Op(int n);
	delegate int Dl(int n);
	class Program
	{
		static int Inc(int n) => n + 1;
		static int Use(Op o) => o(3);
		public static int Run()
		{
			int n = 0;
			for (let w in "a b".Split(' ')) n += w.Length;
			if (n != 2) return 1;
			if (("a" <=> "b") >= 0 || ("b" <=> "a") <= 0 || ("a" <=> "a") != 0) return 2;
			int[][] j = scope int[2][];
			j[0] = scope int[](1, 2);
			j[1] = scope int[](3);
			if (j[0][1] != 2 || j[1].Count != 1) return 3;
			j[0][1] = 9;
			int s = 0;
			for (let r in j) for (let v in r) s += v;
			if (s != 13) return 4;
			int[][] q = scope int[][](j[0], j[1]);
			if (q[1][0] != 3) return 5;
			Op o = => Inc;
			if (o(1) != 2 || Use(o) != 4 || Use(=> Inc) != 4) return 6;
			o = (x) => x * 5;
			if (o(2) != 10) return 7;
			Dl d = scope (x) => x + n;
			if (d(1) != 3) return 8;
			if ("abc".Length != 3 || "abc"[1] != 'b') return 9;
			if (!"abc".StartsWith("ab") || "a,b".IndexOf(',') != 1) return 10;
			if ("x".CompareTo("y") >= 0) return 11;
			return 0;
		}
	}
}

namespace P4
{
	class A { public int x; public int y; String z; }
	struct S { public int p; public float q; }
	class Program
	{
		[Comptime] static int N() { int n = 0; for (let f in typeof(A).GetFields()) n++; return n; }
		[Comptime] static int M() { int n = 0; for (let f in typeof(S).GetFields()) if (f.Name == "q") n++; return n; }
		public static int Run()
		{
			if (N() != 3) return 10 + N();
			if (M() != 1) return 20 + M();
			const int c = N();
			if (c != 3) return 1;
			return 0;
		}
	}
}

namespace P5
{
	class C { public int n = 3; }
	class Program
	{
		static void Free(C c) { delete c; }
		public static int Run()
		{
			let bump = scope BumpAllocator();
			let c = new:bump C();
			let d = new C();
			Free(d);
			return c.n - 3;
		}
	}
}

namespace P6
{
	class Program
	{
		public static int Run()
		{
			int n = 65; int* p = &n; void* v = &n;
			let s = scope String();
			p.ToString(s);
			if (!s.StartsWith("(int*)0x") || s.Length < 18) return 1;
			let t = scope String();
			t.AppendF("{}", p);
			if (t != s || scope $"{p}" != s) return 2;
			t.Clear(); v.ToString(t);
			if (!t.StartsWith("0x") || !s.EndsWith(t)) return 3;
			uint8* z = null;
			if (scope $"{z}" != "(uint8*)0x0'00000000") return 4;
			char8* c = "text";
			if (!(scope $"{c}").StartsWith("(char8*)0x") || StringView(c) != "text") return 5;
			Object o = scope box 5;
			if (let i = o as int?) { if (i != 5) return 6; } else return 7;
			if (let f = o as float?) return 8;
			return 0;
		}
	}
}

class Program
{
	public static int Main()
	{
		if (P1.Program.Run() != 0) { Console.WriteLine("P1: {}", P1.Program.Run()); return 1; }
		if (P2.Program.Run() != 0) { Console.WriteLine("P2: {}", P2.Program.Run()); return 2; }
		if (P3.Program.Run() != 0) { Console.WriteLine("P3: {}", P3.Program.Run()); return 3; }
		if (P4.Program.Run() != 0) { Console.WriteLine("P4: {}", P4.Program.Run()); return 4; }
		if (P5.Program.Run() != 0) { Console.WriteLine("P5: {}", P5.Program.Run()); return 5; }
		if (P6.Program.Run() != 0) { Console.WriteLine("P6: {}", P6.Program.Run()); return 6; }
		return 0;
	}
}
