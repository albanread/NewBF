// expect: 142
// IL-T2b: a C-style `for` generator with two yields per iteration, a local
// live across a yield (`sq`), a `continue` and a `break` in the loop body, a
// `yield break`, and statements after the loop. Values: k=0 → 0,0; k=1 skipped
// (continue); k=2 → 2,4; k=3 → 3,9; k=4 breaks; then 100, then yield break
// before 999. Sum = 0+0+2+4+3+9+100 = 118 over 7 values.
class Program {
	[Coroutine]
	public static List<int32> Pairs(int32 limit) {
		for (int32 k = 0; k < limit; k++) {
			if (k == 1) continue;
			if (k == 4) break;
			int32 sq = k * k;
			yield return k;
			yield return sq;
		}
		yield return 100;
		yield break;
		yield return 999;
	}

	public static int32 Main() {
		int32 sum = 0;
		int32 n = 0;
		for (var x in Pairs(10)) { sum += x; n += 1; }
		return sum + n * 3 + 3;   // 118 + 21 + 3 = 142
	}
}
