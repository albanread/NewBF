// expect: 74
// N5: struct locals with `~this()` are destroyed exactly once on every exit
// edge: per loop iteration (including `continue` and `break`) and on `return`
// from a nested block. Each dtor adds its tag to a running sum.
class Log {
	public static int32 sSum;
	public static int32 sCount;
}
struct Res {
	public int32 mTag;
	public this(int32 t) { mTag = t; }
	public ~this() { Log.sSum += mTag; Log.sCount += 1; }
}
class Program {
	static int32 Early(int32 n) {
		Res outer = .(10);
		for (int32 i = 0; i < 10; i++) {
			Res inner = .(1);
			if (i == n) {
				return i;                  // inner (1) then outer (10)
			}
		}
		return -1;
	}
	public static int32 Main() {
		for (int32 i = 0; i < 6; i++) {
			Res r = .(2);
			if (i == 1) { continue; }
			if (i == 4) { break; }
		}                                  // 5 iterations ran: 5 dtors, sum 10
		int32 e = Early(3);                // 4 inner (sum 4) + outer (10): 5 dtors
		if (e != 3) { return 1; }
		return Log.sCount * 5 + Log.sSum;  // 10 dtors * 5 + sum 24 = 74
	}
}
