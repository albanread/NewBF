// expect: 0
// N20: multi-index and `params` indexers (`sa[3, 4, 5] = 9`, upstream's
// Indexers.bf:155); overloaded indexers get distinct symbols; a virtual
// indexer dispatches through the vtable, `base[i]` does not.
class Program {
	struct SA {
		public int mA;
		public int this[int index] { get { return 1; } }
		public int this[params int[] indices] {
			get mut { int total = 0; for (var i in indices) total += i; mA += total; return total; }
			set mut { for (var i in indices) mA += i; mA += value * 1000; }
		}
	}
	class Grid {
		public int[] mCells = new int[12] ~ delete _;
		public int this[int r, int c] { get => mCells[r * 4 + c]; set => mCells[r * 4 + c] = value; }
	}
	public static int32 Main() {
		int bad = 0;
		SA sa = default;
		if (sa[0] != 1) { bad |= 1; }
		sa[3, 4, 5] = 9;
		if (sa.mA != 9012) { bad |= 2; }
		int a = sa[3, 4, 5];
		if (a != 12 || sa.mA != 9024) { bad |= 4; }
		Grid g = scope .();
		g[2, 3] = 7;
		if (g[2, 3] != 7 || g.mCells[11] != 7) { bad |= 8; }
		bad |= VProgram.Check();
		return (int32)bad;
	}
}
class VProgram {
	class A { public virtual int this[int i] { get { return 123; } } }
	class B : A {
		public override int this[int i] { get { return 234; } }
		public int BaseIndex { get { return base[2]; } }
		public int this[float f] { get { return 5; } }
	}
	public static int Check() {
		B b = scope .();
		A a = b;
		if (a[0] != 234 || b[0] != 234 || b.BaseIndex != 123 || b[1.5f] != 5) { return 16; }
		return 0;
	}
}
