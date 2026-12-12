// expect: 0
// N39: an unqualified call takes the closest overload, a generic one too, as
// a qualified call does; an ordinary one where the two are alike.
using System;
enum Colour { Red, Green }
interface IShape { int Sides(); }
class Square : IShape { public int Sides() => 4; }
class Plain { }
class Program {
	static String Show(int n) => "int";
	static String Show<T>(T v) => "T";
	static int C(int n) => 1;
	static int C<T>(T v) => 2;
	static int Sides<T>(T s) where T : IShape => s.Sides();
	static int Sides(Object o) => 0;
	static int32 Twice<T>(T v, delegate T(T) f) where T : struct => (int32)sizeof(T);
	static U Via<T, U>(T v, delegate U(T) f) => f(v);
	static int32 sBad = 0;
	static void T(StringView n, bool ok) { if (ok) return; sBad++; Console.WriteLine("BAD {}", n); }
	static int32 Main() {
		T("int", Show(3) == "int" && Program.Show(3) == "int");
		T("double", Show(2.5) == "T" && Program.Show(2.5) == "T");
		T("text", Show("abc") == "T");
		String s = scope String("x");
		T("string", Show(s) == "T" && Program.Show(s) == "T");
		T("case", Show(Colour.Green) == "T" && C(Colour.Red) == 2);
		Colour c = .Red;
		T("enum", C(c) == 2 && Program.C(c) == 2);
		uint64 u = 4;
		T("uint64", Show(u) == "T");
		int8 i8 = 4;
		T("int8", Show(i8) == "T");
		T("char", Show('c') == "T" && Show(true) == "T");
		T("where", Sides(scope Square()) == 4 && Sides(scope Plain()) == 0);
		T("lambda", Twice(c, scope (x) => x) == sizeof(Colour));
		T("result", Via(3, scope (x) => (x == 3 ? "three" : "other")) == "three");
		T("result2", Via("abc", scope (x) => x.Length) == 3);
		T("result3", Via(2, scope (x) => { if (x > 1) return 2.5; return 1.5; }) == 2.5);
		return sBad;
	}
}
