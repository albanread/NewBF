// expect: 0
// N40: overloads of a base and its derived classes, and other forms found in upstream's sources that were refused.
using System.Collections;
using System;

namespace P1
{
	interface IDescribed { int Tag(); }
	class Attr<T> { public int mV = 1; public int Two() => 2; }
	class Reg
	{
		public struct Walk { public int a = 1; public int Sum() => a; }
		public struct Walk<T> { public int b = 2; public int Sum() => b + sizeof(T); }
		public Walk All() { return Walk(); }
		public Walk<T> All<T>() { return Walk<T>(); }
		public static Reg.Walk<T> Of<T>() { return Reg.Walk<T>(); }
	}
	class Wid
	{
		public void Pair(String s) { s.Append("W"); }
		public virtual void Paste(String s) { s.Append("a"); }
		public void Paste(String s, String extra) { s.Append(extra); }
		public void Paste() { }
	}
	class Ed : Wid
	{
		void Pair(String s) { s.Append("E"); base.Pair(s); }
		public void Paste(String s, bool indent = false) { s.Append(indent ? "t" : "f"); }
		public void Run(String s) { Pair(s); Paste(s, "line"); Paste(s, true); }
	}
	struct Span2 { public int t; public this(int n) { t = n; } }
	struct Date
	{
		public int t; public this(int n) { t = n; }
		public static Date operator -(Date d, Span2 s) => Date(d.t - s.t);
		public static Span2 operator -(Date a, Date b) => Span2(a.t - b.t);
		public static Date operator +(Date d, Span2 s) => Date(d.t + s.t);
	}
	class Base2 { } class Deriv : Base2 { public int mN = 3; }
	class Pers { public String Alloc() => mS; String mS = new .("k") ~ delete _; }
	class Program
	{
		const char8* cName = "const";
		public static int RunAll()
		{
			let r = scope Reg();
			Reg.Walk w = r.All(); Reg.Walk<int32> x = r.All<int32>(); let y = Reg.Of<int16>();
			if (w.Sum() != 1 || x.Sum() != 6 || y.Sum() != 4) return 1;
			let s = scope String(); let e = scope Ed();
			e.Run(s); e.Pair(s);
			if (s != "EWlinetW") { Console.WriteLine(s); return 2; }
			Date a = .(10), b = .(4); Span2 one = .(1);
			Date c = a - one;
			Date d = a - (a - b) - one;
			if (c.t != 9 || d.t != 3) return 3;
			Base2 o = scope Deriv();
			if (let z = o as Deriv && z.mN == 3) {} else return 4;
			StringView sv = cName; if (sv != "const") return 5;
			let p = scope Pers();
			String q = p.Alloc()..Append("1")..AppendF("{}", 2);
			if (q != "k12") return 6;
			return 0;
		}
	}
}

namespace P2
{
	struct TS : int64 { public static TS operator -(Self a, Self b) => .((int64)a - (int64)b); public this(int64 n) { this = (TS)n; } }
	struct Date
	{
		public int64 t; public this(int64 n) { t = n; }
		public static Date operator -(Date d, TS s) => Date(d.t - (int64)s);
		public static TS operator -(Date a, Date b) => TS(a.t - b.t);
	}
	class Pers { public String Alloc() => mS; String mS = new .("k") ~ delete _; public String P { get; set; } }
	class Program
	{
		static int T(StringView s) => s.Length; static Result<void> App(String s, int n) { s.Append("x"); return .Ok; }
		public static int RunAll()
		{
			Date a = .(10), b = .(4); TS one = (TS)1;
			Date c = a - one - one; TS d = a - b;
			if (c.t != 8 || (int64)d != 6) return 3;
			const char8* cP = "Prop";
			StringView sv = cP; if (sv != "Prop" || !sv.Contains("ro") || T(cP) != 4) return 5;
			let p = scope Pers(); p.P = p.Alloc()..AppendF("{0} {1}", 1, 2);
			if (p.P != "k1 2") return 6;
			return 0;
		}
	}
}

namespace P3
{
	class Program { static Result<void> F() => .Ok; static String P(String s) => s;
	 static Result<void> App(String s) { return .Ok; }
	 public static int RunAll() { let s = scope String(); String q; q = s..Append("a")..Append("b"); String r = P(s..Append("c")); return r.Length - 3; } }
}

class Program
{
	public static int Main()
	{
		if (P1.Program.RunAll() != 0) { Console.WriteLine("P1: {}", P1.Program.RunAll()); return 1; }
		if (P2.Program.RunAll() != 0) { Console.WriteLine("P2: {}", P2.Program.RunAll()); return 2; }
		if (P3.Program.RunAll() != 0) { Console.WriteLine("P3: {}", P3.Program.RunAll()); return 3; }
		return 0;
	}
}
