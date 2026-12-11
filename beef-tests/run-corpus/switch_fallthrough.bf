// expect: 0
// N22: `fallthrough;` continues into the next arm's body (upstream Switches.bf:200).
class Program {
	static int Sw(int val, bool doBreak) {
		int result;
		switch (val) {
		case 0:
			if (doBreak) { result = 10; break; }
			result = 11;
			fallthrough;
		case 1:
			result = 12;
		default:
			result = 13;
		}
		return result;
	}
	static int Acc(int val) {
		int r = 0;
		switch (val) {
		case 0: r += 1; fallthrough;
		case 1: r += 10; fallthrough;
		case 2: r += 100;
		case 3: r += 1000;
		default: r = -1;
		}
		return r;
	}
	public static int32 Main() {
		int bad = 0;
		if (Sw(0, true) != 10) bad |= 1;
		if (Sw(0, false) != 12) bad |= 2;
		if (Sw(1, false) != 12) bad |= 4;
		if (Sw(5, false) != 13) bad |= 8;
		if (Acc(0) != 111 || Acc(1) != 110 || Acc(2) != 100 || Acc(3) != 1000) bad |= 16;
		return (int32)bad;
	}
}
