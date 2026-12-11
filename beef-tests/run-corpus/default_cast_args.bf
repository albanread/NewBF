// expect: 0
// N11: a bare `default` and a `(.)x` cast as call arguments take the
// parameter's type (they lowered to `undef` or a diagnostic).
using System;
struct Pt { public int32 mX; public int32 mY; }
class Box {
	public int64 mV;
	public int64 Put(int64 v, Pt p) { mV = v + p.mX; return mV; }
}
class Program {
	static int32 M1(Pt p, void* ptr) => p.mX + p.mY + (ptr == null ? 0 : 100);
	static int32 M2(int8 a, float f) => (int32)a + (int32)f;
	public static int32 Main() {
		int32 bad = 0;
		if (M1(default, default) != 0) bad += 1;
		int64 big = 300;
		if (M2((.)(big - 290), (.)big) != 310) bad += 2;
		Box b = scope .();
		if (b.Put((.)7, default) != 7) bad += 4;
		if (Program.M2(default, 1.5f) != 1) bad += 8;
		return bad;
	}
}
