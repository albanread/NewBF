// expect: 0
// N17: a dotted type name after `scope`/`new`: `scope Outer.C()`,
// `new Outer.C(7)`, and a nested value struct `scope Outer.S(3)` (an S*).
using System;
class Outer {
	public class C { public int mX = 5; public this() {} public this(int x) { mX = x; } }
	public struct S { public int mA; public this(int a) { mA = a; } }
}
class Program {
	public static int32 Main() {
		int32 bad = 0;
		Outer.C c = scope Outer.C();
		if (c.mX != 5) { bad |= 1; }
		var d = new Outer.C(7);
		if (d.mX != 7) { bad |= 2; }
		delete d;
		Outer.S* s = scope Outer.S(3);
		if (s.mA != 3) { bad |= 4; }
		return bad;
	}
}
