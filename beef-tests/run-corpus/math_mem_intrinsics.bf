// expect: 0
// N11: Math.Sqrt/Pow/FusedMultiplyAdd (float and double, libm) and
// Internal.MemSet/MemCmp/MemMove with upstream's signatures.
using System;
class Program {
	public static int32 Main() {
		int32 bad = 0;
		if (Math.Sqrt(9.0f) != 3.0f) bad += 1;
		if (Math.Sqrt(16.0) != 4.0) bad += 2;
		if (Math.Pow(2.0f, 3.0f) != 8.0f) bad += 4;
		if (Math.FusedMultiplyAdd(2.0, 3.0, 4.0) != 10.0) bad += 8;
		uint8* a = new uint8[8]*;
		uint8* b = new uint8[8]*;
		Internal.MemSet(a, 7, 8);
		Internal.MemSet(b, 7, 8);
		if (Internal.MemCmp(a, b, 8) != 0) bad += 16;
		b[3] = 0x80;
		if (Internal.MemCmp(a, b, 8) >= 0) bad += 32;
		if (Internal.MemCmp(a, b, 0) != 0) bad += 64;
		Internal.MemMove(a, b, 8);
		if (a[3] != 0x80) bad += 128;
		if (Math.Floor(2.5) != 2.0 || Math.Abs(-1.5f) != 1.5f) bad += 256;
		delete a;
		delete b;
		return bad;
	}
}
