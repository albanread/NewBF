// expect: 0
// N32: `[IgnoreErrors(true)] { …; v }` is `false` when its block does not
// compile (the errors are dropped and its code never runs) and `v`, run,
// when it does.
using System;
class A { public int GetA(float f) => 1; }
class C { public int GetC(float f) => 3; }
class Program {
	static int sRuns = 0;
	static int Bump() { sRuns++; return sRuns; }
	public static int32 Main() {
		int32 bad = 0;
		function int (A this, float f) funcA = => A.GetA;
		if ([IgnoreErrors(true)] { funcA = => C.GetC; true }) bad |= 1;
		if ([IgnoreErrors(true)] { Bump(); NoSuchName(); true }) bad |= 2;
		if (sRuns != 0) bad |= 4;
		if (!([IgnoreErrors(true)] { Bump(); true })) bad |= 8;
		if (sRuns != 1) bad |= 16;
		int v = [IgnoreErrors] { 40 + Bump() };
		if (v != 42) bad |= 32;
		A a = scope .();
		if (funcA(a, 0) != 1) bad |= 64;
		return bad;
	}
}
