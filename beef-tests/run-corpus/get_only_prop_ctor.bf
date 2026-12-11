// expect: 0
// N20: a get-only auto-property (`P { get; }`) is assigned in a constructor
// of its type, by bare name or through `this` (upstream's Properties.bf:91).
class Program {
	struct Pair {
		public int mA;
		public this(int a) { mA = a; }
	}
	struct Holder {
		public Pair B { get; }
		public int N { get; }
		public this() {
			B = .(7);
			this.N = 5;
		}
	}
	class Box {
		public int V { get; }
		public this(int v) { V = v * 2; }
	}
	public static int32 Main() {
		int bad = 0;
		Holder h = .();
		if (h.B.mA != 7) { bad |= 1; }
		if (h.N != 5) { bad |= 2; }
		Box b = scope .(21);
		if (b.V != 42) { bad |= 4; }
		return (int32)bad;
	}
}
