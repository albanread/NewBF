// expect: 0
// N37: an interface's overloads have a slot each; a derived class implements
// what its base does; explicit and repeated implementations.
using System;
interface IO { int A(int x); int A(String s); int A(int x, int y); }
class O1 : IO { public int A(int x) => 1; public int A(String s) => 2; public int A(int x, int y) => 3; }
interface IB { int Base(); int Both(); } interface ID : IB { int Der(); }
class Bd : ID { public int Base() => 10; public virtual int Both() => 11; public int Der() => 12; } class Be : Bd { public override int Both() => 21; }
class Be2 : Bd, IB { public int Base() => 30; }
interface IE { int E(); } class Ex : IE, IB { int IE.E() => 5; public int E() => 6; public int Base() => 1; public int Both() => 2; }
class Program {
	static int32 sBad = 0;
	static void T(StringView n, bool ok) { if (ok) return; sBad++; Console.WriteLine("BAD {}", n); }
	static int32 Main() {
		IO o = scope O1(); T("ov1", o.A(1) == 1); T("ov2", o.A("x") == 2); T("ov3", o.A(1, 2) == 3);
		ID d = scope Be(); T("inh", d.Base() == 10 && d.Both() == 21 && d.Der() == 12);
		IB b = d; T("up", b.Base() == 10 && b.Both() == 21);
		T("back", ((ID)b).Der() == 12);
		IB b2 = scope Be2(); T("reimpl", b2.Base() == 30);
		Ex ex = scope Ex(); IE e = ex; T("expl", e.E() == 5 && ex.E() == 6);
		T("cast", ((IB)(Object)ex).Both() == 2);
		T("is", (Object)ex is IE);
		Object no = scope O1(); T("isnot", !(no is IE));
		T("as", (no as IE) == null);
		return sBad;
	}
}
