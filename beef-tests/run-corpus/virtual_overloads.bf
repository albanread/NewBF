// expect: 0
// N37: each overload of a virtual method has a slot of its own, with its
// defaults (they shared the one of the name, so the last won).
using System;
class A { public virtual int V(int x) => 1; public virtual int V(String s) => 2; public virtual int V() => 3; public virtual int Dv(int a = 7) => a; }
class B : A { public override int V(String s) => 20; public override int V() => 30; public override int Dv(int a = 8) => a * 2; }
class C : B { public override int V(int x) => 100; }
class Program {
	static int32 sBad = 0;
	static void T(StringView n, bool ok) { if (ok) return; sBad++; Console.WriteLine("BAD {}", n); }
	static int32 Main() {
		A a = scope A(); T("a", a.V(1) == 1 && a.V("x") == 2 && a.V() == 3);
		a = scope B(); T("b1", a.V(1) == 1);
		T("b2", a.V("x") == 20);
		T("b3", a.V() == 30);
		a = scope C(); T("c1", a.V(1) == 100);
		T("c2", a.V("x") == 20);
		T("c3", a.V() == 30);
		T("dv", a.Dv() == 14);
		return sBad;
	}
}
