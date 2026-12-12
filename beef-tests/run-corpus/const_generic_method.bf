// expect: 0
// N33: const generic parameters of methods (`where C : const int`). The
// value comes from an explicit argument (`Times<int, 4>`, `const -2`) or,
// for `params float[C]`, from the number of arguments (MethodCalls.bf's
// `AddFloats(1.0f, 2, 3)`); `C` is a value in the body and sizes arrays
// (`int[N]`). A fixed-size array (also `int[0]`) passes as an
// `IEnumerable<int>` and to `List.AddRange` (SizedArrays.bf).
using System;
using System.Collections;

class Program
{
	public static float AddFloats<C>(params float[C] vals) where C : const int
	{
		float total = 0;
		for (var val in vals)
			total += val; // each argument
		return total;
	}

	static int Times<T, N>(T x) where N : const int where T : var
	{
		return (int)x * N;
	}

	static int Len<N>() where N : const int
	{
		int[N] a = default;
		return a.Count + N;
	}

	static int SumAll<T>(T items) where T : IEnumerable<int>
	{
		int sum = 0;
		for (let item in items.GetEnumerator())
			sum += item;
		return sum;
	}

	static int32 Main()
	{
		int32 bad = 0;
		if (AddFloats(1.0f, 2, 3) != 6.0f) { bad |= 1; }
		if (AddFloats(1.5f) != 1.5f) { bad |= 2; }
		if (Times<int, 4>(5) != 20) { bad |= 4; }
		if (Times<int, const -2>(5) != -10) { bad |= 8; }
		if (Len<3>() != 6) { bad |= 16; }

		int[0] empty = .();
		if (SumAll(empty) != 0) { bad |= 32; }
		int[2] two = .(3, 4);
		if (SumAll(two) != 7) { bad |= 64; }
		List<int> list = scope .();
		list.AddRange(empty);
		list.AddRange(two);
		if (list.Count != 2 || list[1] != 4) { bad |= 128; }
		return bad;
	}
}
