// expect: 0
// N11: `(.)x` takes its type from context: the other operand of a binary
// operator, and `int` in an index (`arr[(.)1]`). Both were a diagnostic.
// And a store through a cast pointer: `*((float*)&x) = 1.5f`.
using System;
class Program {
	static int Named(int p0, int p1, float p2) { return 20000 + p0 * 100 + p1 * 10 + (.)p2; }
	public static int32 Main() {
		int32 bad = 0;
		if (Named(1, 2, 3.0f) != 20123) bad += 1;
		int32[] arr = scope int32[](5, 6, 7);
		uint8 k = 2;
		if (arr[(.)k] != 7) bad += 2;
		int64 big = 40;
		int32 small = 2;
		if ((.)big + small != 42) bad += 4;
		if (small * (.)big != 80) bad += 8;
		int32 bits = 0;
		*((float*)&bits) = 1.5f;
		if (bits != 0x3FC00000) bad += 16;
		if (*((float*)&bits) != 1.5f) bad += 32;
		return bad;
	}
}
