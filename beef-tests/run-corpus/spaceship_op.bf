// expect: 0
// N9: `a <=> b` on integers and floats gives -1, 0 or 1 (an `int`). Before
// N9 it lowered to `undef` with no diagnostic; any binary operator NewBF
// cannot lower is now a diagnostic.
using System;
class Program {
	static int Cmp(double a, double b) { return a <=> b; }
	public static int32 Main() {
		int32 bad = 0;
		if (!(1 <=> 2 < 0)) bad += 1;
		if (2.5 <=> 1.0 != 1) bad += 2;
		int8 a = -120;
		int8 b = 100;
		if ((a <=> b) != -1) bad += 4;
		if (Cmp(3.0, 3.0) != 0) bad += 8;
		uint32 u = 7;
		if ((u <=> 7) != 0) bad += 16;
		return bad;
	}
}
