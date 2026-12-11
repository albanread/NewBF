// expect: 0
// N22: `break LABEL` / `continue LABEL` target the labeled loop or switch
// (upstream Switches.bf:218), and a `break`/`continue` runs the `defer`s of
// the blocks it leaves (Switches.bf NestedBreakDefer).
class Program {
	static int sDefers;
	static int Labeled(int val, int innerVal) {
		OUTER:
		switch (val) {
		case 0:
			switch (innerVal) {
			case 0:
				break OUTER;
			default:
				return 3;
			}
			return 1;
		default:
			return 2;
		}
		return 0;
	}
	static int Grid() {
		int n = 0;
		ROWS: for (int i < 5) {
			for (int j < 5) {
				if (j > i) continue ROWS;
				if (i == 4) break ROWS;
				n++;
			}
		}
		return n;
	}
	static int BreakDefer(int val, bool doBreak) {
		switch (val) {
		case 0:
			{
				defer { sDefers++; }
				if (doBreak)
					break;
			}
			return 1;
		default:
			return 2;
		}
		return 0;
	}
	public static int32 Main() {
		int bad = 0;
		if (Labeled(0, 0) != 0 || Labeled(0, 1) != 3 || Labeled(1, 0) != 2) { bad |= 1; }
		if (Grid() != 10) { bad |= 2; }
		if (BreakDefer(0, true) != 0 || BreakDefer(0, false) != 1 || sDefers != 2) { bad |= 4; }
		int k = 0;
		for (int i < 3) {
			defer { k += 10; }
			if (i == 1) continue;
			k++;
		}
		if (k != 32) { bad |= 8; }
		return (int32)bad;
	}
}
