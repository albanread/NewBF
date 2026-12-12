// expect: 0
// `defer::`, `scope::` and the method's own `defer` and `scope` end in one
// order, the last first. `[=]` in a struct's method copies the struct.
using System;

class Program {
	static int sLog;
	static void Log(int n) { sLog = sLog * 10 + n; }
	class D { public int mN; public this(int n) { mN = n; } public ~this() { Program.Log(mN); } }

	static void Between() {
		{
			defer:: Log(1);
			D d = scope:: D(2);
			defer:: Log(3);
		}
		Log(4);
	}

	static void Mixed(bool b) {
		defer:: Log(1);
		D d = scope D(2);
		defer:: Log(3);
		if (b) {
			defer:: Log(5);
			D e = scope:: D(6);
			defer:: Log(7);
		}
		D f = scope D(8);
		defer Log(9);
		Log(4);
	}

	static void Loop(int leave) {
		for (int i < 2) {
			defer:: Log(1);
			D d = scope:: D(2);
			D e = scope D(8);
			defer:: Log(3);
			if (i == leave) { return; }
		}
		Log(4);
	}

	static void Deleted(bool b) {
		if (b) { defer:: Log(1); }
		D d = scope D(2);
		D e = scope D(3);
		if (b) { delete d; }
		Log(4);
	}

	static int Take(delegate void() f) { f(); return 1; }

	static void Closures(bool b) {
		int n = 5;
		if (b) {
			defer:: Log(1);
			delegate void() f = scope:: () => Log(n);
			defer:: f();
		}
		Log(4);
	}

	struct S {
		public int mA;
		public int Test() mut {
			mA = 5;
			delegate int() f = scope [=] () => mA;
			delegate int() g = scope [&] () => mA;
			delegate int() h = scope () => this.mA;
			delegate void() k = scope () => { mA = 1000; };
			k();
			mA = 9;
			return f() * 100 + g() * 10 + h();
		}
	}

	static int Run(function void() f) { sLog = 0; f(); return sLog; }

	static int32 Main() {
		int32 bad = 0;
		if (Run(=> Between) != 4321) { bad |= 1; }
		sLog = 0; Mixed(true);
		if (sLog != 498765321) { bad |= 2; }
		sLog = 0; Mixed(false);
		if (sLog != 498321) { bad |= 4; }
		sLog = 0; Loop(5);
		if (sLog != 884321321) { bad |= 8; }
		sLog = 0; Loop(0);
		if (sLog != 8321) { bad |= 16; }
		sLog = 0; Loop(1);
		if (sLog != 88321321) { bad |= 32; }
		sLog = 0; Deleted(true);
		if (sLog != 2431) { bad |= 64; }
		sLog = 0; Deleted(false);
		if (sLog != 432) { bad |= 128; }
		sLog = 0; Closures(true);
		if (sLog != 451) { bad |= 256; }
		S s = .();
		if (s.Test() != 595 || s.mA != 9) { bad |= 512; }
		return bad;
	}
}
