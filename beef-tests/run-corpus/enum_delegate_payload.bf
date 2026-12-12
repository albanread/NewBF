// expect: 0
// N28: a `delegate`/`function` payload holds the function value (code and
// target); it was stored as `undef`, and deleting it freed a wild pointer.
// A lambda takes the payload's signature, or a cast's.
using System;

class Program {
	enum Job { case None; case Run(delegate int()); }
	enum Op { case None; case Call(function int(int) f); }

	static int Twice(int x) => x * 2;

	public static int32 Main() {
		int32 bad = 0;
		int k = 5;
		Job j = .Run(new () => k + 1);
		if (j case .Run(var dlg)) {
			if (dlg() != 6) { bad |= 1; }
			delete dlg;
		} else { bad |= 1; }

		j = .Run((delegate int()) new () => 9);
		if (j case .Run(var dlg)) {
			if (dlg() != 9) { bad |= 2; }
			delete dlg;
		} else { bad |= 2; }

		// (another local: NewBF's signature check follows a local, not a case)
		Op o = .Call(=> Twice);
		switch (o)
		{
		case .Call(let f): if (f(21) != 42) { bad |= 4; }
		default: bad |= 4;
		}
		return bad;
	}
}
