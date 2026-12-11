// expect: 0
// N21: `get mut` beside `get`, `set mut` beside `set`, and `M() mut` beside
// `M()` are separate overloads. The `mut` one runs on a mutable receiver (a
// `var`/typed local, `this`, a field of one); the plain one on a `let` local
// or an rvalue (upstream Indexers.bf:150, Properties.bf:170).
class Program {
	struct SA {
		public int mA;
		public int this[int index] { get { return 1; } get mut { return 2; } }
		public int this[params int[] indices] {
			get mut { int total = 0; for (var i in indices) total += i; mA += total; return total; }
		}
		public int E { get { return 10; } get mut { return 20; } }
		public int GetVal() { return 3; }
		public int GetVal() mut { mA += 1; return 4; }
		public int Inner() mut { return GetVal() + this.E; }
	}
	struct Holder { public SA mS; }
	static SA Make() { return default; }
	public static int32 Main() {
		int bad = 0;
		SA sa = default;
		let sa2 = sa;
		if (sa[0] != 2) { bad |= 1; }
		if (sa2[0] != 1) { bad |= 2; }
		if (sa.E != 20 || sa2.E != 10) { bad |= 4; }
		if (sa.GetVal() != 4 || sa.mA != 1) { bad |= 8; }
		if (sa2.GetVal() != 3 || sa2.mA != 0) { bad |= 16; }
		Holder h = default;
		if (h.mS[0] != 2 || h.mS.E != 20) { bad |= 32; }
		if (Make().GetVal() != 3 || Make().E != 10) { bad |= 64; }
		if (sa[1, 2] != 3) { bad |= 128; }
		if (sa.Inner() != 24) { bad |= 256; }
		return (int32)bad;
	}
}
