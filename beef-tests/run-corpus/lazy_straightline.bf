// expect: 6
// IL-T2a: a straight-line `[Coroutine]` generator is lowered LAZILY: its body
// and `List<int32>` return type are rewritten so it returns a synthesized
// value-struct enumerator whose `MoveNext` resumes after the last yield. The
// `foreach` enumerator branch drives it unchanged. `sCalls` proves laziness:
// the code between yields runs only as the consumer pulls values.
class Program {
	static int32 sCalls = 0;
	static int32 Note(int32 v) { sCalls += 1; return v; }

	[Coroutine]
	public static List<int32> Nums() {
		yield return Note(1);
		yield return Note(2);
		yield return Note(3);
	}

	public static int32 Main() {
		int32 sum = 0;
		for (var x in Nums()) {
			if (sCalls != x) { return -1; }   // one value produced per pull
			sum += x;
		}
		return sum;   // 1 + 2 + 3 = 6
	}
}
