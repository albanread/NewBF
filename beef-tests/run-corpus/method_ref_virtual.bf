// expect: 0
// N17: a reference to a virtual method dispatches: an unbound `=> GetB`
// (Functions.bf:47) and a bound `scope => a.GetB` call the override of the
// receiver's runtime type.
using System;
class A {
	public int mA = 123;
	public int GetA(float f) { return mA + (int)f; }
	public virtual int GetB(float f) { return mA + (int)f + 1000; }
}
class B : A {
	public override int GetB(float f) { return mA + (int)f + 2000; }
}
class C : B {
	public int BindVirtual() => CallBound(this, => GetB);
	static int CallBound<T>(T target, function int(T this, float f) method) where T : class {
		return method(target, 100.0f);
	}
}
class Program {
	public static int32 Main() {
		int32 bad = 0;
		C c = scope .();
		if (c.BindVirtual() != 2223) { bad |= 1; }
		A a = c;
		delegate int(float) d = scope => a.GetB;
		if (d(1.0f) != 2124) { bad |= 2; }
		return bad;
	}
}
