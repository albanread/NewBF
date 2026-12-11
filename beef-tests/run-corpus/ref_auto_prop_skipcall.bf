// expect: 0
// N21: `ref T P { get mut; set mut; }` returns a reference to its backing
// field, so `P.mA += n` changes the stored value (upstream Properties.bf:39).
// `[SkipCall]` on a property: the getter does not run and the read is the
// type's default (Properties.bf:61).
class Program {
	struct SA {
		public int mA;
		public this() { mA = 111; }
		public this(int a) { mA = a; }
	}
	struct SB {
		public SA B { get; set mut; }
		public ref SA B2 { get mut; set mut; }
		public this() {
			B = .();
			SA sa = .();
			sa.mA += 2000;
			B2 = sa;
			B2.mA += 3000;
		}
	}
	static int sRuns;
	struct SC {
		public int C => 123;
		[SkipCall]
		public int D { get { sRuns++; return 123; } }
	}
	public static int32 Main() {
		int bad = 0;
		SB sb = .();
		SA sa2 = sb.B2;
		if (sa2.mA != 5111) { bad |= 1; }
		sb.B2.mA = 7;
		if (sb.B2.mA != 7) { bad |= 2; }
		if (sb.B.mA != 111) { bad |= 4; }
		SC sc = default;
		if (sc.C != 123 || sc.D != 0 || sRuns != 0) { bad |= 8; }
		return (int32)bad;
	}
}
