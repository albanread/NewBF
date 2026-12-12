// expect: 0
// N37: integer arithmetic has upstream's types: the difference of two
// unsigned numbers (and minus one) is signed and twice as wide, unless an
// unsigned number is wanted; two widths meet in the type that is wanted.
using System;
class Program {
	static int32 sBad = 0;
	static void T(StringView n, bool ok) { if (ok) return; sBad++; Console.WriteLine("BAD {}", n); }
	static int64 R(uint32 a, uint32 b) { return a - b; }
	static uint32 Ru(uint32 a, uint32 b) { return (a - b) >> 28; }
	static void P(int v, int w) { if (v == w) return; sBad++; Console.WriteLine("BAD {} {}", v, w); }
	static int32 Main() {
		uint32 a = 1, b = 2; uint8 x = 3, y = 5; uint16 p = 3, q = 60000; int32 i = 5; int16 j = -7; int8 k = -128;
		T("and prec", 5 & 3 == 1); T("shift prec", 1 << 2 + 1 == 8);
		P(R(a, b), -1); P(Ru(a, b), 15); P(a - b, -1); P(x - y, -2); P(x - y - y, -7);
		var d = a - b; P(d, -1); T("type", sizeof(decltype(d)) == 8); var e = x - y; T("type2", sizeof(decltype(e)) == 2);
		int z = q * x; P(z, 180000); int64 w = a - b + 1; P(w, 0);
		int m = p * i; P(m, 15); int n = i + j; P(n, -2); int64 neg = -(int64)a; P(neg, -1);
		if (a - b < a) { sBad++; }
		uint32 c = a - b; T("c", c == uint32.MaxValue); c = (a - b) / 2; T("c/2", c == 0x7FFFFFFF); int64 cs = (a - b) / 2; P(cs, 0);
		int idx = y; idx -= x; P(idx, 2); x -= y; P(x, 254); x += 10; P(x, 8);
		P(k / -1, 128); P(-k, -128); int32 mn = int32.MinValue; P(mn % 10, -8);
		uint32 ww = a &- b; T("&-", ww == uint32.MaxValue); P((int)(a &- b), 4294967295);
		int32 sh = 1; sh <<= 31; P(sh, int32.MinValue); P(sh >> 31, -1); uint32 us = 0x80000000; P(us >> 31, 1);
		uint8 sb = 0x81; sb <<= 1; P(sb, 2); P(sb << 7, 0); char8 ch = 'a' + 1; T("char", ch == 'b'); P(ch - 'a', 1); ch -= 1; T("ch", ch == 'a');
		int64 mixed = i * 3000000000; P(mixed, 15000000000); double dd = i / 2; T("dd", dd == 2); float ff = i / 2.0f; T("ff", ff == 2.5f); dd = (double)i / 2; T("dd2", dd == 2.5);
		uint64 u = 5; int64 s = -3; P((int64)u + s, 2); P(Math.Abs(-5), 5); P(Math.Min(i, 3), 3); P((int)Math.Max(2.5f, 1), 2); P(Math.Clamp(12, 0, 10), 10);
		P((int)(char8)66, 66); P((int8)(uint8)200, -56); P((int)(int16)0x12345, 0x2345); bool t = true; P(t ? 1 : 0, 1); P((int)3.7e0, 3); P((int)(uint32)(int32)-1, 4294967295);
		P(7 / 2 * 2, 6); P(-7 >> 1, -4); P(-7 / 2, -3); P(-7 % 4, -3); P(0xFF ^ 0x0F, 0xF0); P(~0, -1); P(1 - -1, 2);
		int32[3] arr = .(1, 2, 3); int ii = 0; arr[ii++] += 5; P(arr[0], 6); P(ii, 1); arr[ii] *= arr[ii + 1]; P(arr[1], 6); P(-x, -8); P(-a, -1); uint16 u6 = 9; int nn = -u6; P(nn, -9); var vn = -y; P(vn, -5);
		int o = 5; o = o++ + ++o; P(o, 12); int tt = 3; tt ^= tt << 2; P(tt, 15); P(i-- - --i, 2);
		return sBad;
	}
}
