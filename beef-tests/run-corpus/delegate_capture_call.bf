// expect: 0
// N34: delegates where a program puts them: called from another lambda,
// copied, in a tuple, in a generic type's field, returned, through an `out`
// parameter; `=> M` infers a delegate type argument; a bare lambda argument
// changes the caller's locals, and captured structs of any size stay whole.
using System;

struct Big { public int a, b, c; }

class Holder<F> where F : delegate int(int x) {
	public F mAction;
	public this(F action) { mAction = action; }
	public int Run(int x) { return mAction(x); }
}

class Program {
	static int sCalls;

	static int Do<T>(T func, int v) where T : delegate int(int a) {
		T copied = func;
		return copied(v) + func(v);
	}
	static void Wrap<F>(F action) where F : delegate void() {
		Action a = scope () => { action(); };
		a();
	}
	static void Make(out Action invoke) { invoke = new () => { sCalls += 10; }; }
	static Action Returned() { return new () => { sCalls += 100; }; }
	static int Mul(int a) { return a * 10; }
	int mK = 4;
	int AddK(int a) { return a + mK; }

	public static int32 Main() {
		if (Do(=> Mul, 5) != 100 || Do(scope => Mul, 5) != 100) { return 1; }
		Program p = scope .();
		if (Do(=> p.AddK, 5) != 18) { return 2; }

		int n = 1;
		Wrap(() => { n += 2; });
		Wrap(() => { n++; });
		if (n != 4) { return 3; }
		if (scope $"{Do((a) => a + n, 5)}" != "18") { return 4; }

		Action b;
		Make(out b);
		b();
		let c = Returned();
		c();
		delete b;
		delete c;
		if (sCalls != 110) { return 5; }

		(int, Action) pair = (7, scope () => { sCalls++; });
		pair.1();
		Action viaPair = scope () => { pair.1(); };
		viaPair();
		if (sCalls != 112) { return 6; }

		Big big = .() { a = 1, b = 2, c = 3 };
		int z = 9;
		int got = 0;
		Wrap(() => { got = big.a + big.b * 10 + big.c * 100 + z * 1000; });
		if (got != 9321) { return 7; }

		delegate int(int) add = scope (x) => x + z;
		let h = scope Holder<delegate int(int x)>(add);
		if (h.Run(1) != 10 || h.mAction(2) != 11) { return 8; }
		return 0;
	}
}
