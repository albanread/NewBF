// expect: 0
// N12: an initializer block `this { … }` runs after the field initializers
// and before the constructor bodies: the derived type's before the base's
// initializers and constructor (N37, as upstream's EmitCtorBody).
using System;
class Program {
	class Base {
		public int mA = 1;
		this { mA *= 11; }
		public this() { mA += 100; }
		public this(int add) { mA += add; }
	}
	class Derived : Base {
		public int mB = 2;
		this { mB = mA * mB + 22; }
	}
	public static int32 Main() {
		int32 bad = 0;
		Base a = scope .();
		if (a.mA != 111) { bad += 1; }
		Base b = scope .(5);
		if (b.mA != 16) { bad += 2; }
		Derived d = scope .();
		if (d.mB != 22 || d.mA != 111) { bad += 4; }
		return bad;
	}
}
