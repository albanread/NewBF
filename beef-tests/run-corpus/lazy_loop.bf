// expect: 6
// IL-T2b: a range-loop `[Coroutine]` generator. The captured arg `n` and the
// synthesized induction state (loop variable + bound) live in fields of the
// enumerator and survive across MoveNext calls: 1 + 2 + 3 = 6.
class Program {
	[Coroutine]
	public static List<int32> Upto(int32 n) {
		for (var i in 1...n)
			yield return i;
	}

	public static int32 Main() {
		int32 sum = 0;
		int32 steps = 0;
		for (var x in Upto(3)) { sum += x; steps += 1; }
		if (steps != 3) { return -1; }
		return sum;
	}
}
