// expect: 0
// N9: `.() { mB = 345 }` (an inferred-type construction followed by an object
// initializer) applies its entries. The parser used to consume the braces
// and drop them, leaving the fields at their defaults.
struct S { public int mA = 123; public int mB; public int mC; }
class Program {
	static S Make() { return .() { mB = 9, mC = 10 }; }
	public static int32 Main() {
		int32 r = 0;
		S sa = .() { mB = 345 };
		if (sa.mB != 345 || sa.mA != 123) r += 1;
		S sb = S() { mB = 5 };
		if (sb.mB != 5) r += 2;
		S sc = Make();
		if (sc.mB + sc.mC != 19 || sc.mA != 123) r += 4;
		return r;
	}
}
