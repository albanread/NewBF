// expect: 0
// N24: `foreach` over a value that is itself an enumerator (upstream
// Constraints.Method2: `TEnumerator param1 where TEnumerator :
// IEnumerator<TElement>`): one with `MoveNext`/`Current`, or one with only
// `GetNext() -> Result<T>`, is driven in place.
using System;
using System.Collections;
struct Countdown : IEnumerator<int32> {
	public int32 mN;
	public this(int32 n) { mN = n; }
	public Result<int32> GetNext() mut {
		if (mN <= 0) return .Err;
		mN--;
		return .Ok(mN + 1);
	}
}
class Program {
	static int32 SumAll<TEnumerator, TElement>(TEnumerator e) where TEnumerator : IEnumerator<TElement> where TElement : var {
		int32 t = 0;
		for (let v in e)
			t += (int32)v;
		return t;
	}
	static int32 SumValues<TEnumerator>(TEnumerator e) where TEnumerator : IEnumerator<KeyValuePair<int32, int32>> {
		int32 t = 0;
		for (let kv in e)
			t += kv.value;
		return t;
	}
	public static int32 Main() {
		int32 bad = 0;
		if (SumAll<Countdown, int32>(Countdown(4)) != 10) bad |= 1;
		Countdown c = .(3);
		int32 s = 0;
		for (var v in c) s += v;
		if (s != 6) bad |= 2;
		Dictionary<int32, int32> d = scope .();
		d.Add(1, 10);
		d.Add(2, 20);
		var en = d.GetEnumerator();
		if (SumValues(en) != 30) bad |= 4;
		s = 0;
		for (let kv in d.GetEnumerator()) s += kv.key;
		if (s != 3) bad |= 8;
		return bad;
	}
}
