// expect: 0
// N19: a local function's `=> expr` body is target-typed by its return type,
// as a method's is (upstream's Delegates.bf:375). It used to be lowered as a
// statement: `.(…)` had no target and the function returned nothing.
class Program {
	struct Pair {
		public int mA, mB;
		public this(int a, int b) { mA = a; mB = b; }
	}
	enum Shade { Light, Dark }
	public static int32 Main() {
		int bias = 10;
		Pair Make(int a) => .(a + bias, 2);
		Shade Pick(bool d) => d ? .Dark : .Light;
		int Twice(int x) => x * 2;
		int bad = 0;
		Pair p = Make(1);
		if (p.mA != 11 || p.mB != 2) { bad += 1; }
		if (Pick(true) != .Dark) { bad += 2; }
		if (Twice(21) != 42) { bad += 4; }
		return (int32)bad;
	}
}
