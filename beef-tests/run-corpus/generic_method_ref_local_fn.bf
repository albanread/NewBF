// expect: 0
// N29: `scope => LocalA` (a delegate of a local function) in a generic
// method binds in each monomorph; a generic method nobody calls emits no
// lambda (its local functions exist only in a monomorph).
using System;

class Program {
	class Box<T> {
		public typealias Getter<T2> = delegate T(T2 val);
	}

	static int Twice<T>(T v) where T : var {
		T LocalA(int16 a) { return v; }
		Box<T>.Getter<int16> dlg = scope => LocalA;
		return (int)dlg(1) * 2;
	}

	static int Unused<T>() {
		T LocalB(int16 a) { return default(T); }
		Box<T>.Getter<int16> dlg = scope => LocalB;
		return 0;
	}

	public static int32 Main() {
		int32 bad = 0;
		if (Twice<int>(21) != 42) { bad |= 1; }
		if (Twice<int16>(4) != 8) { bad |= 2; }
		return bad;
	}
}
