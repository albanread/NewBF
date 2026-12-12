// N38: with index checks on, each bad index stops the program and names its
// line. Each test's program is this file with one value for `which`.
using System;
using System.Collections;

class Program {
	static int[] sArr = new int[3] ~ delete _;
	static int sIndex = 3;

	static int Test(int which) {
		switch (which) {
		case 0: return sArr[sIndex];
		case 1: sArr[sIndex] = 1; return 0;
		case 2: int[3] a = .(1, 2, 3); return a[sIndex];
		case 3: List<int> l = scope .(); l.Add(1); return l[sIndex - 2];
		case 4: List<int> l = scope .(); l.Add(1); l[-1 + (sIndex - 3)] = 4; return 0;
		case 5: Span<int> s = .(sArr); return s[sIndex];
		case 6: String s = scope .("abc"); return (int)s[sIndex];
		case 7: List<int> l = scope .(); l.Add(1); l[sIndex] += 4; return 0;
		case 8: Span<int> s = .(sArr); return s[1...sIndex].Length;
		case 9: return sArr[^(sIndex - 3)];
		default: return 0;
		}
	}

	static int32 Main() {
		Test(0);
		return 0;
	}
}
