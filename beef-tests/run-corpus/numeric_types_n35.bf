// expect: 0
// N35: the type of `var x = a + 2` (the literal takes `a`'s), signed with
// unsigned meeting in `int`, `n.GetType()` of a number, a `Result` in
// arithmetic, `r == .Err(.Overflow)`, `Parse` with a style and `'`
// separators for every integer type, `default(T)` anywhere, and mixins that
// write `*p` or name a static.
using System;
class Program {
	static int32 sBase = 40;
	static mixin Store(int32* p, int32 v) { int32 zero = default; *p = v + sBase + zero; }
	static int32 One(uint8 x) { return x; }
	public static int32 Main() {
		uint16 a = 5; int16 b = -6; int32 c = 7; uint32 d = 4000000000;
		var e = a + 2; var f = c * 2000000000; var g = (int)a + b; var h = (int)d + c; var i = a + d;
		if (sizeof(decltype(e)) != 2 || sizeof(decltype(f)) != 4 || sizeof(decltype(g)) != 8 || sizeof(decltype(i)) != 4) return 1;
		if (f != 1115098112 || g != -1 || h != 4000000007) return 2;
		if ((int64)d < c || (int64)c - d > 0) return 3;
		if (e.GetType() != typeof(uint16) || g.GetType() != typeof(int) || e.GetType() == typeof(int32)) return 4;
		Result<uint16> r0 = 123; Result<int16> r1 = 2000;
		var s = r0 + 2; var t = r0 + r1;
		if (s != 125 || t != 2123 || sizeof(decltype(s)) != 2 || sizeof(decltype(t)) != 8) return 5;
		if (uint8.Parse("256") != .Err(.Overflow) || uint8.Parse("255") == .Err(.Overflow)) return 6;
		if (uint8.Parse("0xFF", .AllowHexSpecifier) != 255 || int8.Parse("-80", .AllowHexSpecifier) != -128) return 7;
		if (int16.Parse("-32'768") != -32768 || uint32.Parse("5'000'000'000") != .Err(.Overflow)) return 8;
		if (int32.Parse("12x") != .Err(.InvalidChar) || int32.Parse("") != .Err(.NoValue)) return 9;
		int32 out1 = 0; int32* p = &out1;
		Store!(p, 2);
		if (out1 != 42) return 10;
		if (c == default(int32) || default(int32) != 0) return 11;
		return 0;
	}
}
