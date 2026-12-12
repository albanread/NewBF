// expect: 0
// N35: float4, int32_4 and bool4 of System.Numerics, `===`, `*(.)&x`.
using System;
using System.Numerics;
class Program {
	static float First(float[3] v) { return v[0] + v[2]; }
	static float FirstRef(ref float[3] v) { v[1] = 9; return v[0]; }
	public static int32 Main() {
		float4 a = .(12, 24, 36, 48);
		float4 b = .(3, 4, 6, 8);
		if (!((a / b) === .(4, 6, 6, 6))) return 1;
		if ((10.0f - b) !== .(7, 6, 4, 2)) return 2;
		if (bool4.MoveMask(a > b) != 15) return 3;
		b.WZYX = .(1, 2, 3, 4);
		if (b !== .(4, 3, 2, 1)) return 4;
		if (float4.Sqrt(a).x <= 3) return 5;
		float4 f = default;
		for (int l < 4) f[l] = (float)(100 + l * 10);
		if (f !== .(100, 110, 120, 130)) return 6;
		int32_4 v = .(0x12345678, -1, -123456789, (int32)0x80000001);
		if ((v >> 40) !== .(0, -1, -1, -1)) return 7;
		if ((v << 1)[1] != -2) return 8;
		if (First(*(.)&a) != 48) return 9;
		if (FirstRef(ref *(.)&a) != 12) return 10;
		if (a.y != 9) return 11;
		return 0;
	}
}
