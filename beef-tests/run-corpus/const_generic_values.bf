// expect: 0
// N35: const generic values that are ranges and structs (upstream's
// ConstExprs.bf): `A<int32, -3...3>`, an open range, the name of a struct
// constant; `value as T?` and `value is T` of a struct value.
using System;

struct Ranged<T, TRange> where TRange : const var
{
	[OnCompile(.TypeInit), Comptime]
	static void TypeInit()
	{
		if (TRange is var)
			return;
		int start = 0;
		int end = 0;
		if (ClosedRange range = TRange as ClosedRange?)
		{
			start = range.Start;
			end = range.End + 1;
		}
		else if (Range range = TRange as Range?)
		{
			start = range.Start;
			end = range.End;
		}
		else
		{
			Compiler.EmitTypeBody(typeof(Self), scope $"""
				public const String cError = "Invalid type: {TRange}";
				""");
			return;
		}
		Compiler.EmitTypeBody(typeof(Self), scope $"""
			public const int cStart = {start};
			public const int cEnd = {end};
			public T[{end - start}] mData;
			""");
	}
}

struct Pair
{
	public int16 mA;
	public int16 mB;
	public this(int16 a, int16 b) { mA = a; mB = b; }
}

class Holder<TValue> where TValue : const var
{
	public int B() { return TValue.mB; }
}

class Count<N> where N : const int
{
	public int Get() { return N; }
}

class Program
{
	const Pair cPair = .(1, 2);
	const Pair cOther = .(3, 4);
	const int cFive = 5;

	public static int32 Main()
	{
		int32 bad = 0;
		if (Ranged<int32, -3...3>.cEnd - Ranged<int32, -3...3>.cStart != 7) { bad |= 1; }
		if (Ranged<int32, 2..<6>.cEnd != 6 || Ranged<int32, 2..<6>.cStart != 2) { bad |= 2; }
		if (Ranged<int32, -3...>.cError != "Invalid type: -3...^1") { bad |= 4; }
		Ranged<int32, 2..<6> r = default;
		r.mData[3] = 7;
		if (r.mData.Count != 4 || r.mData[3] != 7) { bad |= 8; }
		Holder<const cPair> h = scope .();
		Holder<const cOther> h2 = scope .();
		if (h.B() != 2 || h2.B() != 4) { bad |= 16; }
		Count<const cFive> c = scope .();
		Count<5> same = c;
		if (same.Get() != 5) { bad |= 32; }
		Pair p = cPair;
		if (!(p is Pair) || p is Range) { bad |= 64; }
		if (Range q = p as Range?) { bad |= 128; }
		if (Pair q = p as Pair?) { if (q.mB != 2) { bad |= 256; } } else { bad |= 512; }
		return bad;
	}
}
