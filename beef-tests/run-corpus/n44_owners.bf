// expect: 0
// N44: methods mean the same whoever they belong to. Overloads of an enum
// whose cases have no values, and of an interface's methods with bodies, all
// called the first of them; the statics of a generic enum were never set.
using System;

static
{
	static int sSet = 9;
	static int Setting { get => sSet; set { sSet = value; } }
	static int Plus(int a, int b = 1) => a + b;
}

class Around
{
	static int sSeen = 7;
	static int Twice(int a) => a * 2;
	static int Four => 4;

	public enum Plain
	{
		A, B;

		public int F(int a) => a;
		public int F(StringView s) => s.Length;
		public static int S(int a) => a;
		public static int S(String s) => s.Length;
		public int Default(int a = 7, int b = 2) => a * 10 + b;
		public static int Count(params int[] a) => a.Count;
		public int With(delegate int(int) d) => d(4);
		public bool Out(out int a) { a = 3; return true; }
		static int Own => 8;
		static int Less(int a) => a - 1;

		public int Outer() => Twice(5) + sSeen + Four + Setting + Plus(1);
		public int Inner() => Own + Less(4) + Count(1, 2) + F("abc");
		public int Lambda() { delegate int(int) d = scope (a) => a * 2 + F(1) + Underlying + Less(2); return d(4); }
		public int Local() { int L(int a) => a * 2 + F(1) + Twice(1); return L(4); }
		public int Let() { if (Out(let x)) return x; return 0; }
		public void Next() mut { this = .B; }
		public int Next(int a) => a + Underlying;
	}
}

interface IShape
{
	public int F(int a) => 1;
	public int F(float a) => 2;
	public int F(String s) => 3;
	int G(int a, int b);
	public int All() { int n = 3; Change(ref n); delegate int() d = scope () => F(1) * 10 + F("a"); return F(1) * 1000 + F(2f) * 100 + d() + n; }
	public void Change(ref int a) { a = 0; }
	public bool Try(out int a) { a = 5; return true; }
	public int Let() { if (Try(let x)) return x; return 0; }
}
class Shape : IShape { public int G(int a, int b) => a - b; }

interface IOf<T> { public int F(T a) => 1; public int F(T a, int b) => b; public void R(ref T a) { a = default; } public T Z(T a) { T t = a; R(ref t); return t; } }
class Of : IOf<int> { }

enum Gen<T>
{
	case None;
	case Some(T a);
	typealias Item = T;
	public static int[3] sThree = .(1, 2, 3);
	public static String sName = "gen";
	public static int sLater;
	static this() { sLater = 6; }
	public Item Get(Item other) { if (this case .Some(let a)) return a; return other; }
}

// With an alias within, the cases had no values.
enum Aliased { case A; case B(int a); typealias Small = int32; public int F(Small a) => sizeof(Small) + a; }

class Base { public static int Size<T>(T a) => sizeof(T); public int Sub(int a, int b) => a - b; }
class Derived : Base { }

class Program
{
	static int Main()
	{
		let p = Around.Plain.B;
		if (p.F(5) != 5 || p.F("ab") != 2 || Around.Plain.S(6) != 6 || Around.Plain.S("abc") != 3) return 1;
		if (p.Default() != 72 || p.Default(1) != 12 || p.Default(b: 3) != 73 || Around.Plain.Count(1, 2, 3) != 3) return 2;
		if (p.With(scope (x) => x + 1) != 5 || p.Let() != 3) return 3;
		if (p.Outer() != 10 + 7 + 4 + 9 + 2 || p.Inner() != 8 + 3 + 2 + 3) return 4;
		if (p.Lambda() != 8 + 1 + 1 + 1 || p.Local() != 11) return 5;
		var q = Around.Plain.A;
		if (q.Next(2) != 2) return 6;
		q.Next();
		if (q != .B) return 7;

		IShape s = scope Shape();
		if (s.F(1) != 1 || s.F(1f) != 2 || s.F("a") != 3 || s.All() != 1213) return 8;
		if (s.G(b: 2, a: 9) != 7 || s.Let() != 5) return 9;
		IOf<int> o = scope Of();
		if (o.F(3) != 1 || o.F(3, 4) != 4 || o.Z(8) != 0) return 10;

		if (Gen<int>.sThree[2] != 3 || Gen<int8>.sName != "gen" || Gen<int>.sLater != 6 || Gen<int>.None.Get(4) != 4) return 11;
		if (Aliased.B(2).F(1) != 5) return 12;
		if (Derived.Size<int32>(1) != 4 || Derived.Size((int16)1) != 2 || (scope Derived()).Sub(b: 1, a: 4) != 3) return 13;
		Setting += 1;
		return Setting - 10;
	}
}
