// expect: 0
// N14: a `const` field (no `static`) is a static of its type: a literal or a
// constant expression over other consts, read bare or qualified.
class Program {
	const bool cOff = false;
	const bool cOn = true;
	const int cN = 5;
	const int cM = cN * 3 + 1;
	class Inner {
		public const int cK = 40;
		public static int Get() { return cK + 2; }
	}
	public static int32 Main() {
		int32 bad = 0;
		if (cOff) { bad += 1; }
		if (!cOn) { bad += 2; }
		if (cN != 5) { bad += 4; }
		if (cM != 16) { bad += 8; }
		if (Inner.cK != 40 || Inner.Get() != 42) { bad += 16; }
		if (cOff && cN == 5) { bad += 32; }
		return bad;
	}
}
