// expect: 0
// N30: `nameof(x)` is the last name of its argument, unevaluated; two
// constant strings compare by text; `M(.. scope .())` constructs the
// parameter's class (also for a generic method's monomorph) and yields it;
// `new Object()` / `scope Object()` make a plain object.
using System;
using System.Collections;

class Program {
	static int sCalls;
	static int Touch() { sCalls++; return 1; }

	static void GetName<T>(String str) { str.Append(nameof(T)); }
	static void Fill(String str, int n) { for (int i < n) { str.Append('x'); } }

	public static int32 Main() {
		int32 bad = 0;
		var point = (x: 3, y: 4);
		if (nameof(System) != "System") { bad |= 1; }
		if (nameof(System.Collections) != "Collections") { bad |= 1; }
		if (nameof(point) != "point" || nameof(point.x) != "x") { bad |= 2; }
		if (nameof(List<int>) != "List" || nameof(List<int>.Add) != "Add") { bad |= 4; }
		if (nameof(Main) != "Main") { bad |= 8; }
		if (nameof(Touch) != "Touch" || sCalls != 0) { bad |= 16; }
		if ("abc" == "abd" || !("abc" == "abc")) { bad |= 32; }

		if (GetName<String>(.. scope .()) != "T") { bad |= 64; }
		String s = Fill(.. scope .(), 3);
		if (s != "xxx") { bad |= 128; }

		Object o = new Object();
		var so = scope Object();
		if (o == null || so == null || (Object)so == o) { bad |= 256; }
		delete o;
		return bad;
	}
}
