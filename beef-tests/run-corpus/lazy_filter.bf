// expect: 30
// N6: a `yield return` inside an `if` in the loop body. The generator is
// unbounded (the eager path would never return); it yields the even numbers
// only. The `if` becomes its own state that rejoins the loop head.
class Program {
	[Coroutine]
	public static List<int32> Evens() {
		int32 i = 0;
		while (true) {
			i = i + 1;
			if (i % 2 == 0)
				yield return i;
		}
	}

	[Coroutine]
	public static List<int32> Classify(int32 n) {
		for (int32 k = 1; k <= n; k++) {
			if (k % 3 == 0) {
				yield return 100;
			} else if (k % 2 == 0) {
				int32 d = k * 10;
				yield return d;
				yield return d + 1;
			} else {
				if (k > 4) break;
				continue;
			}
			yield return -1;
		}
		yield return 7;
	}

	public static int32 Main() {
		int32 sum = 0;
		int32 taken = 0;
		for (var x in Evens()) {
			sum += x;
			taken += 1;
			if (taken == 4) break;
		}
		if (taken != 4) { return -1; }
		// k=1: continue; k=2: 20,21,-1; k=3: 100,-1; k=4: 40,41,-1; k=5: break; then 7
		int32 acc = 0;
		int32 count = 0;
		for (var y in Classify(10)) { acc += y; count += 1; }
		if (count != 9) { return -2; }
		if (acc != 20 + 21 - 1 + 100 - 1 + 40 + 41 - 1 + 7) { return -3; }
		return sum + 10;   // 2 + 4 + 6 + 8 + 10 = 30
	}
}
