// expect: 0
// N22: `T[?]` takes its length from its `.(…)` initializer, for a static
// field (upstream SizedArrays.bf:23) and a local; `[SkipCall]` on a method
// skips its body (a call yields the default; its arguments still run).
class Program {
	public static int[?] iArr2 = .(12, 23, 34);
	static int32[?] sB = .(1, 2, 3, 4);
	static int sCalls;
	[SkipCall]
	static void Skipped(int v) { sCalls += v; }
	[SkipCall]
	static int SkippedRet() { sCalls++; return 5; }
	static int Bump() { sCalls += 100; return 1; }
	public static int32 Main() {
		int bad = 0;
		if (iArr2.Count != 3 || iArr2[1] != 23) { bad |= 1; }
		iArr2[2] = 7;
		if (iArr2[2] != 7 || sB[3] != 4 || sB.Count != 4) { bad |= 2; }
		int[?] val3 = .(9, 10);
		if (val3.Count != 2 || val3[1] != 10) { bad |= 4; }
		Skipped(Bump());
		if (SkippedRet() != 0) { bad |= 8; }
		if (sCalls != 100) { bad |= 16; }
		return (int32)bad;
	}
}
