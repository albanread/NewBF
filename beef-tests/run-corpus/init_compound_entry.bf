// expect: 0
// N33: a compound entry in an object initializer (`mB += 10`) reads the
// field (its default, or what an earlier entry stored) and combines; before
// N33 it stored the right-hand side alone (Anonymous.bf's `mB += 10000`).
using System;

class Counter
{
	public int mB = 7;
	public float mF = 1.5f;
	public uint8 mBits = 0x0F;
}

struct Pair
{
	public int32 mA;
	public int32 mB;
}

class Program
{
	static int32 Main()
	{
		int32 bad = 0;
		Counter c = scope .() { mB += 10, mF *= 2, mBits &= 0x3 };
		if (c.mB != 17) { bad |= 1; }
		if (c.mF != 3.0f) { bad |= 2; }
		if (c.mBits != 3) { bad |= 4; }
		Pair p = .() { mA = 4, mA <<= 2, mB -= 5 };
		if (p.mA != 16 || p.mB != -5) { bad |= 8; }
		return bad;
	}
}
