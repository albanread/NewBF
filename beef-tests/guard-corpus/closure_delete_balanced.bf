// guard: delegates free what they own. `delete` of a `new` closure frees
// its env; `delete` of a bound method delegate leaves the object (deleted
// after, so freeing it twice would abort); a `scope` lambda's env is freed
// at the end of its scope, and so is a capturing local function's env. The `leakcheck` runner exits 0 iff nothing is
// live after Main returns.
using System;
class Counter {
	public int mN = 5;
	public int Get() { return mN; }
}
class Program {
	static int Call(Func<int> f) { return f(); }
	public static int32 Main() {
		int k = 3;
		Func<int> f = new () => k + 1;
		int r = f();
		delete f;
		Counter c = new Counter();
		Func<int> g = c.Get;
		r += g();
		delete g;
		delete c;
		for (int i = 0; i < 3; i++) {
			r += Call(scope () => k + i);
			Func<int> h = scope () => k * 2;
			r += h();
		}
		for (int i = 0; i < 2; i++) {
			int Add() { return k + i; }
			r += Add();
		}
		return (int32)r;
	}
}
