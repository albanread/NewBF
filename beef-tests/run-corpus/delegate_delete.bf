// expect: 0
// N14: `delete` of a delegate frees the closure env it owns and leaves a
// bound method's object alone; a `scope` lambda's env is freed at the end
// of its scope.
using System;
class Counter {
	public int mN = 5;
	public int Get() { return mN; }
}
class Program {
	static int Call(Func<int> f) { return f(); }
	public static int32 Main() {
		int32 bad = 0;
		int k = 3;
		Func<int> f = new () => k + 1;
		if (f() != 4) { bad += 1; }
		delete f;
		Counter c = new Counter();
		Func<int> g = c.Get;
		if (g() != 5) { bad += 2; }
		delete g;
		c.mN = 6;
		if (c.Get() != 6) { bad += 4; }
		delete c;
		for (int i = 0; i < 3; i++) {
			if (Call(scope () => k + i) != 3 + i) { bad += 8; }
			Func<int> h = scope () => k * 2;
			if (h() != 6) { bad += 16; }
		}
		Func<int> z = new () => 9;
		if (z() != 9) { bad += 32; }
		delete z;
		return bad;
	}
}
