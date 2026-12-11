// expect: 0
// N16: a local function named as a value (`=> LocalA`, `scope => LocalB`,
// `new => OnEvent`) is a `$Func` whose target is its env: it sees the
// enclosing locals by reference, as a call does.
using System;
class Program {
	static int Take(delegate int(int) d) => d(5);
	public static int32 Main() {
		int32 bad = 0;
		int a = 8;
		int LocalA() { return 9; }
		int LocalB() { return a; }
		int Add(int x) { return x + a; }
		function int() func = => LocalA;
		if (func() != 9) { bad += 1; }
		delegate int() dlg = scope => LocalB;
		if (dlg() != 8) { bad += 2; }
		a = 20;
		if (dlg() != 20) { bad += 4; }
		if (Take(scope => Add) != 25) { bad += 8; }
		int seen = 0;
		void OnEvent(Object sender, EventArgs e) { seen++; }
		Event<EventHandler> ev = .();
		ev += new => OnEvent;
		ev(null, null);
		ev.Dispose();
		if (seen != 1) { bad += 16; }
		return bad;
	}
}
