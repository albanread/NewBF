// expect: 0
// N15: `typeof(T).Size` is the byte size of `T` as NewBF lays it out. An
// int-backed enum is an `int32` (NewBF does not narrow or widen enums to
// their declared underlying type yet), a class is a reference.
using System;
enum Color { Red, Green }
enum Flags : uint32 { A = 1, B = (1u << 3) }
struct Pair { public int32 mA; public int64 mB; }
class Obj { public int mX; }
class Program {
	public static int32 Main() {
		int32 bad = 0;
		if (typeof(Color).Size != 4) { bad += 1; }
		if (typeof(Flags).Size != 4) { bad += 2; }
		if (typeof(Pair).Size != 16) { bad += 4; }
		if (typeof(Obj).Size != 8) { bad += 8; }
		if (typeof(int16).Size != 2 || typeof(double).Size != 8) { bad += 16; }
		if ((int)Flags.B != 8) { bad += 32; }
		return bad;
	}
}
