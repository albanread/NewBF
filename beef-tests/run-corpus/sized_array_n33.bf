// expect: 0
// N33: fixed-size arrays, the rest of SizedArrays.bf. A generic call in a
// member mixin is inferred from the mixin's own `int[2]` local (and
// `default` in a mixin is not a caller name); `int[?](11, 12)` takes its
// length from the arguments; a fixed-size array converts to a `Span<T>`
// over its own storage (a local, a call argument); `sizeof(decltype(a))`;
// `==` on arrays of a class compares elements with the class's `<=>`.
using System;
using System.Collections;

class Program
{
	class Key
	{
		public int mId;
		public static int operator<=>(Self lhs, Self rhs) => 0;
	}

	static int SumAll<T>(T items) where T : IEnumerable<int>
	{
		int sum = 0;
		for (let item in items.GetEnumerator())
			sum += item;
		return sum;
	}

	static mixin CheckInMixin(int32 b)
	{
		int[2] two = .(3, 4);
		int[3] zeros = default;
		if (SumAll(two) != 7 || SumAll(zeros) != 0) { b |= 1; }
	}

	static int First(Span<int> s) => s[0];

	static void Bump(Span<int> s)
	{
		s[1] += 100;
	}

	static int32 Main()
	{
		int32 bad = 0;
		CheckInMixin!(bad);

		var four = int[?](11, 12, 13, 14);
		if (four.Count != 4 || four[3] != 14) { bad |= 2; }

		int[2] val1 = .(7, 8);
		Span<int> span = val1;
		span[0] = 9;
		if (val1[0] != 9 || span.Length != 2) { bad |= 4; }
		if (First(val1) != 9) { bad |= 8; }
		Bump(val1);
		if (val1[1] != 108) { bad |= 16; }

		int[3][2] grid = default;
		if (sizeof(decltype(grid)) != sizeof(int) * 6) { bad |= 32; }

		Key k0 = scope .();
		Key k1 = scope .();
		Key[2] a0 = .(k0, k0);
		Key[2] a1 = .(k1, k1);
		if (!(a0 == a1)) { bad |= 64; }
		return bad;
	}
}
