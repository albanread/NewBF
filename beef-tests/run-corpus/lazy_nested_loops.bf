// expect: 6
// N6: nested yielding loops. The resume state is the counters of both
// loops (spilled into the enumerator); an outer `while` around an inner
// range `for`, with a yield between the inner loop and the outer update.
class Program {
	[Coroutine]
	public static List<int32> Pairs(int32 n) {
		int32 a = 0;
		while (a < n) {
			for (var b in 0..<a) {
				yield return a * 10 + b;
			}
			yield return -a;
			a = a + 1;
		}
	}

	[Coroutine]
	public static List<int32> Grid() {
		for (int32 r = 0; r < 3; r++)
			for (int32 c = 0; c < 3; c++) {
				if (c > r) break;
				yield return r * 3 + c;
			}
	}

	public static int32 Main() {
		// a=0: 0 ; a=1: 10, -1 ; a=2: 20, 21, -2 ; a=3: 30,31,32,-3
		int32 s = 0;
		int32 cnt = 0;
		for (var v in Pairs(4)) { s += v; cnt += 1; }
		if (cnt != 10) { return -1; }
		if (s != 0 + 10 - 1 + 20 + 21 - 2 + 30 + 31 + 32 - 3) { return -2; }
		// (0,0)=0 (1,0)=3 (1,1)=4 (2,0)=6 (2,1)=7 (2,2)=8
		int32 g = 0;
		int32 gc = 0;
		for (var v in Grid()) { g += v; gc += 1; }
		if (gc != 6 || g != 28) { return -3; }
		return gc;
	}
}
