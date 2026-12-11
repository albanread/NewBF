// expect: 0
// N18: `=> M` passed to a non-generic method is targeted by that method's
// parameter: a `function R(T this, …)` parameter takes the instance method
// unbound, a same-arity `delegate` binds it to `this`.
class B {
	public int mV = 5;
	public int GetB(float f) => mV + (int)f;
	public static int Use(function int(B this, float f) fn, B b) => fn(b, 2.0f);
	public int Bound(delegate int(float f) d) => d(3.0f);
	public int Test() {
		int bad = 0;
		if (Use(=> GetB, this) != 7) { bad += 1; }
		if (Bound(scope => GetB) != 8) { bad += 2; }
		if (B.Use(=> GetB, this) != 7) { bad += 4; }
		return bad;
	}
}
struct P {
	public int mA = 3;
	public int Add(int x) => mA + x;
	public static int Apply(function int(P this, int x) f, P p) => f(p, 10);
	public static int Run() {
		P p = .();
		return Apply(=> Add, p);
	}
}
class Program {
	public static int32 Main() {
		B b = scope .();
		int bad = b.Test();
		if (P.Run() != 13) { bad += 8; }
		return (int32)bad;
	}
}
