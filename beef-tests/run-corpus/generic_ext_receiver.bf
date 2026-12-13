// expect: 2405
// N25: a generic extension method called on its receiver (`x.Pick(5, false)`,
// `a.SumWith(b)`) infers its type arguments with the receiver first;
// `let d = scope Dictionary<…>()` types `d` for inference; a List converts
// to a Span over its items (it went through Span's `T[]` conversion and
// read a length from before the object).
using System;
using System.Collections;

static class Ext {
	public static T Pick<T>(this T self, T other, bool first) { return first ? self : other; }

	public static int SumWith<T>(this List<T> a, List<T> b) where T : var {
		int s = 0;
		for (var x in a) s += (int)x;
		for (var x in b) s += (int)x;
		return s;
	}
}

class Program {
	static int Cnt<K, V>(Dictionary<K, V> d) where K : IHashable { return d.Count; }

	public static int32 Main() {
		let d = scope Dictionary<int32, int32>();
		d.Add(1, 2);
		d.Add(3, 4);
		let a = scope List<int32>();
		a.Add(1);
		a.Add(2);
		List<int32> b = scope .();
		b.Add(10);
		int32 x = 7;
		int32 y = x.Pick(5, false);             // 5
		int32 z = x.Pick(5, true);              // 7
		int s = a.SumWith(b);                   // 13
		Span<int32> sp = a;
		return (int32)(Cnt(d) * 1000 + s * 10 + y + z * 10 + sp.Length * 100 + sp[1] - 2);
	}
}
