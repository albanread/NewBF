// expect: 0
// N30: block expressions. `{ stmts; value }` in expression position runs
// its statements in a scope of their own, then yields its last expression
// (written with no `;`). A `scope` object made in it is freed when it ends,
// a `defer` in it runs then, and its locals do not leak out.
using System;

class Program {
	static int sDtors;
	static int sDeferred;

	class Probe {
		public int mV = 7;
		public ~this() { sDtors++; }
	}

	static int Twice(int x) { return x * 2; }

	public static int32 Main() {
		int32 bad = 0;
		int num = -1;
		if ( {
				var obj = scope Probe();
				num > 999
			})
		{
			bad |= 1;
		}
		if (sDtors != 1) { bad |= 2; }

		String inStr = "Abc";
		bool b =
		{
			inStr.Length > 1 || 2 == 3
		};
		if (!b) { bad |= 4; }

		int v = {
			int a = 5;
			defer { sDeferred++; }
			let p = scope Probe();
			a * 10 + p.mV
		};
		if (v != 57 || sDtors != 2 || sDeferred != 1) { bad |= 8; }

		int a = 1;
		int w = Twice({ int a2 = a + 2; a2 * a2 });
		if (w != 18 || a != 1) { bad |= 16; }

		// A block whose value is a statement-free expression.
		float f = { 2.5f };
		if (f != 2.5f) { bad |= 32; }
		return bad;
	}
}
