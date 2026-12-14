// expect: 10
// IL-T2b: the proof that laziness exists — an UNBOUNDED generator (the eager
// path would never return). `i` is a pre-loop local live across the yield, so
// it is spilled into the enumerator. The consumer takes 4 values and breaks;
// `taken == 4` guards against an off-by-one resume that still sums to 10.
class Program {
	[Coroutine]
	public static List<int32> Naturals() {
		int32 i = 0;
		while (true) {
			i = i + 1;
			yield return i;
		}
	}

	public static int32 Main() {
		int32 sum = 0;
		int32 taken = 0;
		for (var x in Naturals()) {
			sum += x;
			taken += 1;
			if (taken == 4) break;
		}
		if (taken != 4) { return -1; }
		return sum;   // 1 + 2 + 3 + 4 = 10
	}
}
