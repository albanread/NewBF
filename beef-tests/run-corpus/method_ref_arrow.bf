// expect: 0
// N9: `=> Add` (no parameters, a bare or dotted method name) is a method
// reference, as upstream reads it — not a lambda returning `Add`.
using System;
class Mathx { public static int32 Mul(int32 a, int32 b) { return a * b; } }
class Program {
	static int32 Add(int32 a, int32 b) { return a + b; }
	static int32 Ap(function int32(int32, int32) f) { return f(2, 3); }
	public static int32 Main() {
		int32 bad = 0;
		function int32(int32, int32) f = => Add;
		if (f(1, 2) != 3) bad += 1;
		if (Ap(=> Add) != 5) bad += 2;
		if (Ap(=> Mathx.Mul) != 6) bad += 4;
		function int32(int32, int32) g = Add;
		if (g(4, 4) != 8) bad += 8;
		int32 k = 10;
		function int32() h = () => 7;
		if (h() + k != 17) bad += 16;
		return bad;
	}
}
