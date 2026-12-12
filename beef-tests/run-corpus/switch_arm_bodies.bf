// expect: 0
// N38: a switch arm is a scope of its own, and what its statements name is
// collected like any other's: types, tuples, lambdas, local functions.
using System;
using System.Collections;

class Program {
	static int sLog;
	static void Log(int n) { sLog = sLog * 10 + n; }
	class D { int mN; public this(int n) { mN = n; } public ~this() { Program.Log(mN); } }
	enum Shape { case Dot; case Box(int w, int h); }

	static int Arms(int w) {
		switch (w) {
		case 0:
			List<int16> l = scope .();
			l.Add(7);
			return l[0];
		case 1: int[3] a = .(1, 2, 3); return a[w] + a[^1];
		case 2:
			(int a, float b) t = (4, 2.5f);
			return t.a * 2 + (int)t.b;
		case 3:
			delegate int(int) f = scope (x) => x * w;
			return f(5);
		case 4:
			int Twice(int x) { return x * 2; }
			return Twice(w);
		case 5:
			int n = 1;
			int* p = &n;
			*p = 9;
			return n;
		default: return -1;
		}
	}

	static void Cleanup(int w) {
		switch (w) {
		case 0:
			defer Log(1);
			D d = scope D(2);
			Log(3);
		case 1:
			D d = scope D(4);
			Log(5);
			if (w == 1) { break; }
			Log(6);
		case 2:
			defer Log(7);
			fallthrough;
		default: Log(8);
		}
		Log(9);
	}

	static int Captures(Shape s, int k) {
		int r = 0;
		delegate void() f = scope [&] () => {
			switch (s) {
			case .Dot: r = k;
			case .Box(let w, let h) when w > 10: r = h;
			case .Box(let w, let h): r = w * h + k;
			}
		};
		f();
		return r;
	}

	static int Run(int w) { sLog = 0; Cleanup(w); return sLog; }

	static int32 Main() {
		int32 bad = 0;
		if (Arms(0) != 7) { bad |= 1; }
		if (Arms(1) != 5) { bad |= 2; }
		if (Arms(2) != 10) { bad |= 4; }
		if (Arms(3) != 15) { bad |= 8; }
		if (Arms(4) != 8) { bad |= 16; }
		if (Arms(5) != 9) { bad |= 32; }
		if (Run(0) != 3219) { bad |= 64; }
		if (Run(1) != 549) { bad |= 128; }
		if (Run(2) != 789) { bad |= 256; }
		if (Run(3) != 89) { bad |= 512; }
		if (Captures(.Dot, 3) != 3 || Captures(.Box(2, 5), 1) != 11 || Captures(.Box(11, 5), 1) != 5) { bad |= 1024; }
		return bad;
	}
}
