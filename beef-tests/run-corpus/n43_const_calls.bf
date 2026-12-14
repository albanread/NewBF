// expect: 42
// N43: the length of a fixed-size array may be what a call in a constant gives.
using System;

static class Size
{
	public const int cWide = 4;
	public const bool cBig = cWide > 3;

	public static int Pow(int b, int n)
	{
		int r = 1;
		for (int i < n) r *= b;
		return r;
	}
	public static int Fib(int n) => n < 2 ? n : Fib(n - 1) + Fib(n - 2);
	public static int Bits(uint32 v)
	{
		var v;
		int n = 0;
		while (v != 0)
		{
			n += (int)(v & 1);
			v >>= 1;
		}
		return n;
	}
	public static int Sum(int to)
	{
		int s = 0;
		for (let i in 1...to)
		{
			if (i % 2 == 0) continue;
			if (i > 7) break;
			s += i;
		}
		for (int i = 0; i < 2; i++) s++;
		return s;
	}
}

class Program
{
	const int cFib = Size.Fib(7);
	[Comptime] static int Fact(int n) => n < 2 ? 1 : n * Fact(n - 1);
	const int cFact = Fact(5);

	int8[Size.Pow(2, 5)] mMask;
	static float[Size.cWide * Size.cWide] sGrid;
	static int Last(int[Fact(3)] a) => a[5];

	static int Main()
	{
		// (It was a pointer, of eight bytes.)
		if (sizeof(int8[cFact]) != 120 || sizeof(int32[Size.Pow(3, 2)]) != 36) return 1;
		int[cFib] f = ?;
		f[12] = 5;
		if (f.Count != 13 || f[12] != 5) return 2;
		int[Size.cBig ? 8 : 4] z = .(1, 2, );
		if (z.Count != 8 || z[1] != 2 || z[7] != 0) return 3;
		int[Size.Bits(0xFF)] bits = ?;
		int[Size.Sum(100)] sum = ?;
		if (bits.Count != 8 || sum.Count != 18) return 4;
		let p = scope Program();
		p.mMask[31] = 3;
		if (p.mMask.Count != 32 || p.mMask[31] != 3 || sGrid.Count != 16) return 5;
		if (Last(.(1, 2, 3, 4, 5, 6)) != 6) return 6;
		const int k = Size.Fib(6);
		int[k] eight = ?;
		return eight.Count == 8 ? 42 : 7;
	}
}
