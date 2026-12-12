// expect: 0
// N34: a generic method's parameters with default values may be left out, with
// the type arguments inferred or written.
using System;

class Program {
	static int Pick<T>(T v, int k = 3, bool b = true) where T : var { return b ? (int)v * k : 0; }
	static void Run<T>(T del, bool skip = false) where T : delegate void() { if (!skip) { del(); } }
	int mBase = 100;
	int Add<T>(T v, int more = 5) where T : var { return mBase + (int)v + more; }

	public static int32 Main() {
		if (Pick(5) != 15 || Pick(5, 4) != 20 || Pick(5, 4, false) != 0 || Pick<int32>(2) != 6) { return 1; }
		int a = 0;
		Run(() => { a += 10; });
		Run(() => { a += 10; }, true);
		if (a != 10) { return 2; }
		Program p = scope .();
		return p.Add(1) == 106 && p.Add(1, 2) == 103 ? 0 : 3;
	}
}
