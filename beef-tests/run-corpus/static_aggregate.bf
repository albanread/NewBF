// expect: 0
// N21: aggregate statics: a fixed-size array (`static int[8] iArr = .(…)`,
// upstream SizedArrays.bf:22) and a struct are module globals, read, written
// and indexed in place, bare or through their type.
class Program {
	struct Pt { public int mX; public int mY; public this(int x, int y) { mX = x; mY = y; } }
	public static int[8] iArr = .(123, 234, 345, );
	static Pt sP = .(1, 2);
	static Pt sZero;
	class Other {
		public static int[4] sNums = .(7, 8, 9, 10);
		public static Pt sQ = .(30, 40);
	}
	public static int32 Main() {
		int bad = 0;
		if (iArr[0] != 123 || iArr[2] != 345 || iArr[3] != 0) { bad |= 1; }
		iArr[4] = 9;
		if (iArr[4] != 9) { bad |= 2; }
		if (sP.mX != 1 || sP.mY != 2 || sZero.mX != 0) { bad |= 4; }
		sP.mX = 5;
		sP = .(sP.mX + 1, 0);
		if (sP.mX != 6) { bad |= 8; }
		Other.sNums[1] += 100;
		if (Other.sNums[1] != 108 || Other.sNums[3] != 10) { bad |= 16; }
		Other.sQ.mY = 41;
		Pt q = Other.sQ;
		if (q.mX != 30 || q.mY != 41) { bad |= 32; }
		return (int32)bad;
	}
}
