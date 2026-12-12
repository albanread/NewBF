// expect: 3313
// N25: a generic value struct called by name constructs it, as `Pt(1, 2)`
// and `.(…)` do: `Span<int32>(arr)` lowered to an undefined value.
using System;

struct Pair<T> {
	public T a;
	public T b;
	public this(T x, T y) { a = x; b = y; }
}

class Program {
	static int32 Len<T>(T[] arr) {
		var sp = Span<T>(arr);
		return (int32)sp.Length;
	}

	public static int32 Main() {
		var p = Pair<int32>(3, 4);
		Pair<int32> q = Pair<int32>(5, 6);
		int32[] arr = scope int32[] (1, 2, 3);
		var s = Span<int32>(arr);
		var t = Span<int32>(&arr[1], 2);
		return p.a + p.b + q.b + (int32)s.Length * 100 + Len<int32>(arr) * 1000 + t[1] - 3;
	}
}
