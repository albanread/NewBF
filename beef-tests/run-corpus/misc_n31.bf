// expect: 0
// N31: smaller pieces met in upstream's tests. `f.Invoke(args)` calls a
// `function`/`delegate` local; `&list[i]` is the address of a List element
// (pointer subtraction counts elements); `for (x in a.GetEnumerator())`
// over a fixed-size array, also inside a generic method; a program's own
// `Range` type shadows corlib's.
using System;
using System.Collections;

class Range { public int32 mEnd = 3; }

class Program
{
	static int32 sCalls;
	static void Func() { sCalls++; }
	static int32 Twice(int32 x) => x * 2;

	static int SumAll<T>(T items) where T : IEnumerable<int>
	{
		int sum = 0;
		for (let item in items.GetEnumerator())
			sum += item;
		return sum;
	}

	public static int32 Main()
	{
		int32 bad = 0;
		function void() func = => Func;
		if (func != null)
			func.Invoke();
		function int32(int32) tw = => Twice;
		if (sCalls != 1 || tw.Invoke(4) != 8) bad |= 1;

		List<int32> list = scope .();
		for (int i < 10)
			list.Add((int32)i);
		var ptr0 = &list[0];
		var ptr9 = &list[9];
		if (ptr9 - ptr0 != 9 || *ptr9 != 9) bad |= 2;
		*ptr0 = 40;
		if (list[0] != 40) bad |= 2;

		int[3] arr = .(1, 2, 3);
		int t = 0;
		for (let v in arr.GetEnumerator())
			t += v;
		if (t != 6 || SumAll(arr) != 6) bad |= 4;

		Range r = scope .();
		if (r.mEnd != 3) bad |= 8;
		return bad;
	}
}
