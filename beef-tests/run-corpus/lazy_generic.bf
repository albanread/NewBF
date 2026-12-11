// expect: 21
// N6: generic [Coroutine] generators — a generic method (the enumerator is
// a generic struct `__Gen…<T>`) and a static generator of a generic class
// (the owner's `T` and its static methods flow through).
class Gen {
	[Coroutine]
	public static List<T> Repeat<T>(T value, int32 times) {
		for (int32 k = 0; k < times; k++)
			yield return value;
	}
}

class Box<T> {
	public static int32 Rounds() { return 2; }

	[Coroutine]
	public static List<T> Twice(T a, T b) {
		for (int32 k = 0; k < Rounds(); k++) {
			yield return a;
			yield return b;
		}
	}
}

class Program {
	public static int32 Main() {
		int32 sum = 0;
		for (var v in Gen.Repeat<int32>(3, 3)) sum += v;          // 9
		int64 big = 0;
		for (var w in Gen.Repeat<int64>(2, 2)) big += w;          // 4
		for (var x in Box<int32>.Twice(1, 1)) sum += x;           // 4
		if (big != 4) { return -1; }
		return sum + (int32)big + 4;                              // 9 + 4 + 4 + 4 = 21
	}
}
