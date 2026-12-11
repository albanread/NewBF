// expect: 0
// N10: default parameter values (a call that omits them used to link to an
// undefined symbol), an initializer's property and `Add` entries picking the
// overload whose omitted params have defaults (from upstream's
// Initializers.bf), and `.()` zeroing the fields with no initializer.
struct StructA {
	public int mA = 123;
	public int mB;
	public int mC;
	public int mD;
	public int ValC { set mut { mC = value; } }
	public void Add(float val, float? val2 = 234) mut { mD += (int)val; mD += (int)val2 * 10; }
	public void Add(int val) mut { mD += (int)val * 1000; }
}
class Calc {
	public int32 mBase = 100;
	public int32 Plus(int32 a, int32 b = 5) { return mBase + a + b; }
	public static int32 Twice(int32 a, int32 k = 2) { return a * k; }
}
class Program {
	static int32 F(int32 a, int32 b = 5, int32 c = 10) { return a + b + c; }
	public static int32 Main() {
		int32 bad = 0;
		if (F(1) != 16) { bad += 1; }
		if (F(1, 2) != 13) { bad += 2; }
		if (F(1, 2, 3) != 6) { bad += 4; }
		let c = scope Calc();
		if (c.Plus(1) != 106) { bad += 8; }
		if (Calc.Twice(7) != 14 || Calc.Twice(7, 3) != 21) { bad += 16; }
		StructA sa = .() { mB = 345, ValC = 456, 567.8f, 789 };
		if (sa.mA != 123 || sa.mB != 345 || sa.mC != 456) { bad += 32; }
		if (sa.mD != 791907) { bad += 64; }
		StructA sb = .();
		if (sb.mB != 0 || sb.mD != 0) { bad += 128; }
		return bad;
	}
}
