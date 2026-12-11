// expect: 9
// IL-T0: a `[Coroutine]` generator whose shape the lazy transform does not
// support (nested loops that both yield) falls back to the eager List path —
// with a note on stderr — and still produces the eager value.
class Program {
	[Coroutine]
	public static List<int32> Grid() {
		for (int32 a = 0; a < 3; a++) {
			for (int32 b = 0; b < 3; b++) {
				yield return 1;
			}
		}
	}

	public static int32 Main() {
		int32 sum = 0;
		var g = Grid();
		for (var x in g) { sum += x; }
		delete g;
		return sum;   // 9
	}
}
