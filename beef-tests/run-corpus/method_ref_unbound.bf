// expect: 0
// N16: `=> GetA` naming an inherited instance method is decided by the type it
// is assigned to: a `function` with the receiver as an extra first param is the
// method unbound; a `delegate` of the method's arity is bound to `this`.
class A {
	public int mA = 123;
	public int GetA(float f) { return mA + (int)f; }
	public virtual int GetB(float f) { return mA + (int)f + 1000; }
}
class B : A {
	public override int GetB(float f) { return mA + (int)f + 2000; }
	public int Run() {
		function int(B this, float f) m = => GetA;
		delegate int(float f) d = => GetA;
		mA = 5;
		return m(this, 100.0f) + d(1.0f) * 1000;
	}
}
class Program {
	public static int32 Main() {
		B b = scope .();
		if (b.Run() != 105 + 6000) { return 1; }
		return 0;
	}
}
