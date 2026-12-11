// expect: 0
// N8: calling a `function` stored in a field — `o.mOp(a, b)`, bare `mOp(a,
// b)` inside the type, a static `Ops.sNeg(x)` — and a user indexer whose
// struct result is read once per `g[1].y`. Returns a bit per failed check.
struct P { public int32 x; public int32 y; }
class Ops {
	public function int32(int32, int32) mOp;
	public static function int32(int32) sNeg;
	public int32 Run(int32 a, int32 b) { return mOp(a, b); }
}
class Grid {
	public P[] mItems = new P[3];
	public int32 mReads = 0;
	public P this[int i] { get { mReads += 1; return mItems[i]; } }
}
class Program {
	static int32 sCalls = 0;
	static int32 Add(int32 a, int32 b) { return a + b; }
	static int32 Neg(int32 a) { return -a; }
	public static int32 Main() {
		int32 bad = 0;
		let o = scope Ops();
		o.mOp = Program.Add;
		if (o.mOp(2, 3) != 5) { bad += 1; }
		if (o.Run(4, 5) != 9) { bad += 2; }
		Ops.sNeg = Program.Neg;
		if (Ops.sNeg(3) != -3) { bad += 4; }
		let g = scope Grid();
		g.mItems[1].x = 7;
		g.mItems[1].y = 42;
		int32 v = g[1].y;
		if (v != 42) { bad += 8; }
		if (g.mReads != 1) { bad += 16; }
		if (g[1].x + g[1].y != 49 || g.mReads != 3) { bad += 32; }
		delete g.mItems;
		return bad;
	}
}
