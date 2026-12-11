// expect: 9
// IL-T0: a `[Coroutine]` generator whose shape the lazy transform does not
// support (a `do`-`while` loop that yields; nested yielding loops became lazy in N6) falls back to the eager List path —
// with a note on stderr — and still produces the eager value.
class Program {
	[Coroutine]
	public static List<int32> Grid() {
		int32 a = 0;
		do {
			yield return 1;
			a++;
		} while (a < 9);
	}

	public static int32 Main() {
		int32 sum = 0;
		var g = Grid();
		for (var x in g) { sum += x; }
		delete g;
		return sum;   // 9
	}
}
