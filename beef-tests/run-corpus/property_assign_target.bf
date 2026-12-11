// expect: 118
// N19: `P = .(…)` on a property (bare inside the type, or `obj.P`) is
// target-typed by the setter's parameter (upstream's Properties.bf:45). The
// value used to lower untargeted and the store was dropped.
class Program {
	struct A { public int mA = 111; public this() {} public this(int a) { mA = a; } }
	struct B {
		public A P { get; set mut; }
		public this() { P = .(); }
		public void Put() mut { P = .(7); }
	}
	public static int32 Main() {
		B b = .();
		int r = b.P.mA;
		b.Put();
		return (int32)(r + b.P.mA);
	}
}
