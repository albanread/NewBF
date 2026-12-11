// expect: 0
// N14: `this` is an inferable argument of a generic call (`Show(this)`),
// and a generic call in an `=> expr` method body is instantiated too.
class Program {
	static int Show<T>(T v) where T : class { return v.Get(); }
	static T Same<T>(T v) { return v; }
	class Box {
		public int mV = 7;
		public int Get() { return mV; }
		public int ViaBlock() { return Show(this); }
		public int ViaExpr() => Show(this);
		public int Twice(int x) => Same(x) * 2;
	}
	public static int32 Main() {
		int32 bad = 0;
		Box b = scope .();
		if (b.ViaBlock() != 7) { bad += 1; }
		if (b.ViaExpr() != 7) { bad += 2; }
		if (b.Twice(4) != 8) { bad += 4; }
		return bad;
	}
}
