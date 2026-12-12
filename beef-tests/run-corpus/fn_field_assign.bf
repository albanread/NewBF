// expect: 0
// N40: lambdas, methods and function values stored in `function` fields.
using System;
class B { public function int(int) mA; public function int(int, int) mB; public delegate int(int) mD ~ delete _; public static function int(int) sF; }
struct S { public function int(int) f; }
class Program
{
	static int Sub(int a, int b) => a - b; static int Twice(int n) => n * 2;
	static int Main()
	{
		let b = scope B();
		b.mA = (n) => n + 1;
		if (b.mA(4) != 5) return 1;
		function int(int) loc = => Twice;
		b.mA = loc;
		if (b.mA(4) != 8) return 2;
		b.mA = => Twice;
		if (b.mA(5) != 10) return 3;
		b.mB = (x, y) => { return x * y; };
		if (b.mB(3, 4) != 12) return 4;
		B.sF = (n) => n - 1;
		if (B.sF(4) != 3) return 5;
		S s = .();
		s.f = (n) => n * n;
		if (s.f(5) != 25) return 6;
		let c = scope B() { mA = (n) => n + 3, mB = => Sub }; if (c.mB(9, 2) != 7) return 11;
		if (c.mA(1) != 4) return 7;
		int k = 5;
		c.mD = new (n) => n + k;
		if (c.mD(1) != 6) return 8;
		c.mA = null;
		if (c.mA != null) return 9;
		c.mA = b.mA;
		if (c.mA != b.mA || c.mA(2) != 4) return 10;
		return 0;
	}
}
