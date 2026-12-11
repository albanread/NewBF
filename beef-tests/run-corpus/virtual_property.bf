// expect: 0
// N20: a virtual, override or abstract property dispatches through the
// vtable like a virtual method; `base.P` calls the base's own accessor
// (upstream's Properties.bf ClassB/ClassC).
class Program {
	class B {
		public virtual int V { get => 2; }
		public int Plain { get => 1; }
	}
	class C : B {
		public override int V { get => base.V + 100; }
		public new int Plain { get => base.Plain + 100; }
	}
	abstract class AB {
		public abstract int V { get; }
		public virtual int W { get; set; }
	}
	class AC : AB {
		public int mW;
		public override int V { get => 7; }
		public override int W { get => mW + 1; set { mW = value * 2; } }
	}
	public static int32 Main() {
		int bad = 0;
		C c = scope .();
		B b = c;
		if (b.V != 102 || c.V != 102) { bad |= 1; }
		if (b.Plain != 1 || c.Plain != 101) { bad |= 2; }
		AC ac = scope .();
		AB ab = ac;
		if (ab.V != 7) { bad |= 4; }
		ab.W = 5;
		if (ac.mW != 10 || ab.W != 11) { bad |= 8; }
		return (int32)bad;
	}
}
