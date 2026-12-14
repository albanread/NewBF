// expect: 0
// N44: a class's own method is found past its `I.F`, also in a base; and a
// name means what it did outside until the `const` of its block.
using System;

interface I { int Own(); int Size => 4; static int Make() => 7; }
class B { public int Own() => 9; }
class C : B, I { int I.Own() => 2; }
class D : I { int I.Own() => 3; public int Own() => 5; public int Both() => Own() * 10 + ((I)this).Own(); }

class Program {
	const int cN = 5;
	static int Of<T>(T t) where T : I => t.Own() * 100 + t.Size * 10 + T.Make();
	static int Main() {
		let c = scope C();
		I i = c;
		if (c.Own() != 9 || i.Own() != 2 || i.Size != 4 || Of(c) != 247) return 1;
		let d = scope D();
		if (d.Own() != 5 || d.Both() != 53 || Of(d) != 347) return 2;
		int was = cN;
		const int cN = 8;
		if (was != 5 || cN != 8) return 3;
		return 0;
	}
}
