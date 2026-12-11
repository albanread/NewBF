// expect: 42
// N4: a bare property name inside its type means `this.Prop` (get and set),
// and a nested type sees its enclosing type's statics by bare name.
class Gauge {
	int32 mRaw;
	public int32 Level {
		get { return mRaw / 2; }
		set { mRaw = value * 2; }
	}
	public int32 Bump() {
		Level = Level + 5;      // bare setter of (bare getter + 5)
		return Level;
	}
}
class Outer {
	public static int32 sBase;     // (static initializers are not applied yet)
	public struct Inner {
		public int32 mAdd;
		public int32 Total() { return sBase + mAdd; }
	}
	public static int32 Run() {
		Inner i = .();
		i.mAdd = 5;
		return i.Total();
	}
}
class Program {
	public static int32 Main() {
		Gauge g = new Gauge();
		g.Level = 2;                // mRaw 4
		int32 r = g.Bump();         // 7
		Outer.sBase = 30;
		r += Outer.Run();           // 7 + 35 = 42
		delete g;
		return r;
	}
}
