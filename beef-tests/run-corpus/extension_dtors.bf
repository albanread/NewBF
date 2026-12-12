// expect: 0
// N38: what an extension adds to a type's destruction: its `~this()` and its
// field destructors run with the type's own, the extension's first.
using System;

class Log { public static int sVal; public static void Add(int d) { sVal = sVal * 10 + d; } }

class A { public int mA = 1 ~ { Log.Add(1); }; }
extension A { public int mB = 2 ~ { Log.Add(2); }; }
class B : A { public int mC = 3 ~ { Log.Add(3); }; }

class D { public int mA = 1 ~ { Log.Add(1); }; public ~this() { Log.Add(2); } }
extension D { public int mB = 1 ~ { Log.Add(3); }; public ~this() { Log.Add(4); } }

class E { public int mA; }
extension E { public ~this() { Log.Add(7); } }

class G<T> { public T mA ~ { Log.Add(1); }; }
extension G<T> { public int mB ~ { Log.Add(5); }; }

class Program {
	static int Took() { int v = Log.sVal; Log.sVal = 0; return v; }

	static int32 Main() {
		int32 bad = 0;
		{ scope A(); }
		if (Took() != 21) { bad |= 1; }
		Object o = new B();
		delete o;
		if (Took() != 321) { bad |= 2; }
		delete new D();
		if (Took() != 4321) { bad |= 4; }
		delete new E();
		if (Took() != 7) { bad |= 8; }
		delete new G<int>();
		if (Took() != 51) { bad |= 16; }
		return bad;
	}
}
