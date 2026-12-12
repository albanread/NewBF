// expect: 0
// N28: `x case .B(out v)` assigns `v` either way (the payload on a match,
// zero otherwise), except as a whole `if` condition, where it assigns only
// when it matches (upstream's rule, Enums.TestCases).
using System;

class Program {
	enum Msg { case Quit; case Move(int dist); }

	public static int32 Main() {
		int32 bad = 0;
		Msg m = .Quit;
		int val = 123;
		bool matches = m case .Move(out val);
		if (matches || val != 0) { bad |= 1; }

		val = 123;
		if (m case .Move(out val)) { bad |= 2; }
		if (val != 123) { bad |= 4; }

		val = 123;
		if ((m case .Move(out val)) || (val > 0)) { bad |= 8; }
		if (val != 0) { bad |= 16; }

		m = .Move(42);
		if (m case .Move(out val)) {
			if (val != 42) { bad |= 32; }
		} else { bad |= 32; }
		return bad;
	}
}
