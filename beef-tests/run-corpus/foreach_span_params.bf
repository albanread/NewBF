// expect: 0
// N24: `Span<T>` (ported to the corlib): built from a pointer and a length
// or from a `T[]`, iterated by `foreach` (by value, `in ref`, `@x`), and
// `params Span<T>` packs the call's arguments into a span (upstream
// MethodCalls.ParamsA, Mixins.Accumulate).
using System;
class Program {
	static int Accumulate(params Span<int> args) {
		int total = 0;
		for (int val in args)
			total += val;
		return total;
	}
	static int ParamsA(int a, params Span<int> ints) {
		int result = a;
		for (var i in ints)
			result += i;
		return result;
	}
	static int Len(params Span<int32> xs) { return xs.Length; }
	public static int32 Main() {
		int32 bad = 0;
		if (Accumulate(1, 2, 3) != 6) bad |= 1;
		if (ParamsA(10, 20, 30) != 60 || ParamsA(5) != 5) bad |= 2;
		if (Len() != 0 || Len(7, 8) != 2) bad |= 4;
		int32[4] a = .(1, 2, 3, 4);
		Span<int32> sp = .(&a[1], 2);
		int32 s = 0;
		for (var x in sp) s += x;
		if (s != 5 || sp.Length != 2 || sp[1] != 3) bad |= 8;
		for (var x in ref sp) x = (int32)@x + 10;
		if (a[1] != 10 || a[2] != 11 || a[3] != 4) bad |= 16;
		int32[] heap = scope .(4, 5, 6);
		Span<int32> hs = heap;
		s = 0;
		for (var x in hs) s += x;
		if (s != 15 || hs.Slice(1).Length != 2 || hs.Slice(1)[0] != 5) bad |= 32;
		int32[] dst = scope int32[3];
		hs.CopyTo(dst);
		if (dst[2] != 6) bad |= 64;
		var e = hs.GetEnumerator();
		s = 0;
		while (e.MoveNext()) s += e.Current;
		if (s != 15) bad |= 128;
		return bad;
	}
}
