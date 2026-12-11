// expect: 0
// N12: field destructors `int mA = 0 ~ Log(5);`, `~ delete _`, `~ { … }`.
// A destructor runs its body, then its fields' destructors in reverse
// declaration order, then the base destructor, and only then its own
// method-scope `defer::`/`scope::` cleanup. A `return` in the body still runs
// the fields and the base; a `return` in a field destructor ends only that one.
using System;
class Program {
	static int sLog;
	static void Log(int n) { sLog = sLog * 10 + n; }

	class Inner {
		public ~this() { Log(7); }
	}
	class Late {
		public ~this() { Log(6); }
	}
	class Base {
		public int mB = 0 ~ Log(5);
		public bool mStop;
		public ~this() {
			Log(4);
			if (mStop) { return; }
			Log(9);
		}
	}
	class Derived : Base {
		public int mD = 0 ~ Log(3);
		public ~this() {
			defer:: Log(2);
			scope:: Late();
			Log(1);
			if (mStop) { return; }
			Log(8);
		}
	}
	class NoDtor {
		public bool mSkip;
		public int mA = 0 ~ { Log(3); if (mSkip) { return; } Log(4); };
		public int mB = 0 ~ Log(5);
	}
	class Owner {
		public Inner mIn = new Inner() ~ delete _;
		public int mN = 2 ~ if (_ == 2) Log(_);
	}
	class OnlyDerivedFields : Base {
		public int mX = 0 ~ Log(1);
	}

	public static int32 Main() {
		int32 bad = 0;
		sLog = 0; delete new Derived();
		if (sLog != 18349562) { bad += 1; }
		sLog = 0; delete new Derived() { mStop = true };
		if (sLog != 134562) { bad += 2; }
		sLog = 0; delete new NoDtor();
		if (sLog != 534) { bad += 4; }
		sLog = 0; delete new NoDtor() { mSkip = true };
		if (sLog != 53) { bad += 8; }
		sLog = 0; delete new Owner();
		if (sLog != 27) { bad += 16; }
		sLog = 0;
		{
			Owner o = scope Owner();
			o.mN = 3;
		}
		if (sLog != 7) { bad += 32; }
		sLog = 0; delete new OnlyDerivedFields();
		if (sLog != 1495) { bad += 64; }
		return bad;
	}
}
