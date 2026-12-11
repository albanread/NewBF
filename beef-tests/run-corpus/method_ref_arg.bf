// expect: 0
// N17: `=> M` passed as an argument is decided by the callee's parameter
// type, with the inferred type arguments bound (Functions.bf:46): a
// `function int(T this, float)` is the method unbound, a `delegate` of the
// method's arity is bound to `this`.
using System;
class A {
	public int mA = 123;
	public int GetA(float f) { return mA + (int)f; }
}
class B : A {
	public int GetC(float f) => mA + (int)f + 3000;
	public int BindInherited() => CallBound(this, => GetA);
	public int BindOwn() => CallBound(this, => GetC);
	public int BindDelegate() => CallDlg(this, => GetA);
	static int CallBound<T>(T target, function int(T this, float f) method) where T : class {
		return method(target, 100.0f);
	}
	static int CallDlg<T>(T target, delegate int(float f) method) where T : class {
		return method(5.0f);
	}
}
class Program {
	public static int32 Main() {
		int32 bad = 0;
		B b = scope .();
		if (b.BindInherited() != 223) { bad |= 1; }
		if (b.BindOwn() != 3223) { bad |= 2; }
		if (b.BindDelegate() != 128) { bad |= 4; }
		return bad;
	}
}
