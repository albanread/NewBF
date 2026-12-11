// expect: 0
// N14: `Enum.GetMaxValue<E>()`, `GetMinValue<E>()` and `GetCount<E>()` of
// an int-backed enum are constants; the first two have the enum's type.
// A case value may be a constant expression (`-2`, `1 << 3`, `F | 1`).
using System;
class Program {
	enum EnumA { A, B }
	enum EnumC { X = 3, Y = -2, Z = 7 }
	enum EnumJ : uint32 { L = 1, M = (1u << ((L.Underlying) + 1)) }
	enum EnumD { F = 1 << 3, G = F | 1, H = -(2 * 3), I }
	public static int32 Main() {
		int32 bad = 0;
		var ea = Enum.GetMaxValue<EnumA>();
		if (ea != .B) { bad += 1; }
		if (Enum.GetCount<EnumA>() != 2) { bad += 2; }
		EnumC lo = Enum.GetMinValue<EnumC>();
		if (lo != .Y) { bad += 4; }
		if ((int)Enum.GetMaxValue<EnumC>() != 7) { bad += 8; }
		if ((int)EnumD.G != 9 || (int)EnumD.H != -6 || (int)EnumD.I != -5) { bad += 16; }
		if ((int)EnumJ.M != 4) { bad += 32; }
		return bad;
	}
}
