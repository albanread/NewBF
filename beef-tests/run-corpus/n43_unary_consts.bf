// expect: 42
// N43: a constant or a static that starts as `~5`, `!false`, `+3` or `-(5)`
// (each was 0 or `false`), and arithmetic with a plain number in it whose high
// bits count: `(u + 1) == 0`, `1UL << 63 >> 1`, `let d = a - 1`.
using System;

class Holder { public int mA = ~5; public bool mB = !false; public int mC = +3; public int P { get; set; } = ~7; }

class Program
{
	const int cNot = ~5;
	const int cPlus = +3;
	const int cNeg = -(5);
	const bool cYes = !false;
	const uint32 cMask = ~0xF;
	const uint8 cByte = ~1;
	const uint64 cAll = ~0UL;
	const uint64 cHalf = ~0UL / 2;
	const uint32 cHigh = ~0x8 >> 4;
	const float cF = -(2.5f);
	static int sNot = ~5;
	static int sNeg = -(5);
	static bool sYes = !false;
	static uint16 sMask = ~0xF0;
	static int? sMaybe = ~3;

	static int Main()
	{
		if (cNot != -6 || cPlus != 3 || cNeg != -5 || !cYes || cF != -2.5f) return 1;
		if (cMask != 0xFFFFFFF0 || cByte != 254 || cAll != 0xFFFFFFFFFFFFFFFF || cHalf != 0x7FFFFFFFFFFFFFFF || cHigh != 0x0FFFFFFF) return 2;
		if (sNot != -6 || sNeg != -5 || !sYes || sMask != 0xFF0F || sMaybe.Value != -4) return 3;
		let h = scope Holder();
		if (h.mA != -6 || !h.mB || h.mC != 3 || h.P != -8) return 4;

		uint32 u = 0xFFFFFFFF;
		if ((u + 1) != 0 || u + 1 > 5 || (u + 1) / 2 != 0 || (u * 2) >> 1 != 0x7FFFFFFF) return 5;
		uint8 b = 255;
		if (b + 1 != 0 || !(b + 1 < 5)) return 6;
		int wide = b + 1;
		if (wide != 256) return 7;
		int32 i = int32.MaxValue;
		if (i + 1 >= 0) return 8;
		uint64 top = 1UL << 63 >> 1;
		if (top != 0x4000_0000_0000_0000 || ((1UL << 63) / 3) != 3074457345618258602) return 9;
		uint32 small = 0x8 >> 1 | ~0x8 >> 4;
		if (small != 0x0FFFFFFF) return 10;

		uint8 z = 0;
		let d = z - 1;
		if (d != -1 || d.GetType() != typeof(int16) || !(z - 1 < 0)) return 11;
		uint32 w = 0;
		let e = w - 1;
		if (e != -1 || e.GetType() != typeof(int64)) return 12;
		w = w - 1;
		if (w != 0xFFFFFFFF) return 13;
		return 42;
	}
}
