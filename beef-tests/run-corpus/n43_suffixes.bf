// expect: 42
// N43: `4U` is a `uint`, `4L` an `int64` and `4UL` a `uint64` (all were
// `int`s: `~0UL / 2` was 0); `~8` where a `uint32` is wanted is one.
using System;

enum Flags : uint32 { A = 1U, B = 0x80000000U, C = 1 << 4 }

[Align(16U)]
struct Wide { public uint8 mB; }

class Program
{
	const uint64 cBig = ~0UL / 2;
	static uint32 sMask = ~0xFFU;
	static int Which(uint a) => 1;
	static int Which(int a) => 2;
	static int Which(int64 a) => 3;
	static int Given(int a = 4L, uint32 b = 5U) => a * 10 + (int)b;
	static void Name<T>(T v, String to) { typeof(T).GetName(to); to.Append(' '); }

	static int Main()
	{
		let s = scope String();
		Name(4, s); Name(4U, s); Name(4L, s); Name(0x4UL, s); Name(2f, s); Name(2d, s);
		if (s != "int uint int64 uint64 float double ") return 1;
		Object o = 4U;
		if (!(o is uint) || o is int) return 2;
		if (Which(4U) != 1 || Which(4) != 2 || Which(4L) != 3) return 3;
		if (~0UL / 2 != 0x7FFFFFFFFFFFFFFFUL || cBig != 0x7FFFFFFFFFFFFFFFUL || !(~4U > 10)) return 4;
		let low = 1L << 40;
		if (low != 0x100_0000_0000 || low.GetType() != typeof(int64) || (3 + 4L).GetType() != typeof(int64)) return 5;
		uint32 m = ~8;
		if (m != 0xFFFFFFF7U) return 6;
		m &= ~1;
		m &= ~2U;
		if (m != 0xFFFFFFF4 || sMask != 0xFFFFFF00) return 7;
		uint8 b = ~(1 | 2);
		if (b != 252) return 8;
		if (sizeof(Flags) != 4 || (uint32)Flags.B != 0x80000000 || alignof(Wide) != 16 || Given() != 45) return 9;
		uint64 h = 14695981039346656037UL;
		h ^= 5;
		h &*= 1099511628211UL;
		if (h != 12638147618137026400UL) return 10;
		switch (h & 7UL) { case 0U: default: return 11; }
		return 42;
	}
}
