// expect: 0
// N31: `int64.Parse(sv, .HexNumber)` / `uint64.Parse` with `NumberStyles`
// (decimal or hex, `0x` optional, the whole uint64 range, overflow and empty
// input are errors), `Int`/`UInt` limits, `T.MinValue` in a generic method
// bound to a primitive, and `decltype(e) x` declaring a local of e's type.
using System;

class Program
{
	static int32 sBad;

	static void Ok64(StringView s, int64 want, NumberStyles style = .Number)
	{
		if (int64.Parse(s, style) case .Ok(let v)) { if (v != want) sBad++; } else sBad++;
	}
	static void Err64(StringView s, NumberStyles style = .Number)
	{
		if (!(int64.Parse(s, style) case .Err)) sBad++;
	}
	static void OkU(StringView s, uint64 want, NumberStyles style = .Number)
	{
		uint64 r = uint64.Parse(s, style);
		if (r != want) sBad++;
	}
	static void ErrU(StringView s, NumberStyles style = .Number)
	{
		if (!(uint64.Parse(s, style) case .Err)) sBad++;
	}
	static bool MinMax<T>(T lo, T hi) where T : IMinMaxValue<T>
	{
		return T.MinValue == lo && T.MaxValue == hi;
	}

	public static int32 Main()
	{
		Ok64("1234567890", 1234567890L);
		Ok64("+1234567890", 1234567890L);
		Ok64("-9876543210", -9876543210L);
		Ok64("0x123456789abcdef", 81985529216486895L, .HexNumber);
		Ok64("0X123456789ABCDEF", 81985529216486895L, .HexNumber);
		Ok64("ff", 255, .HexNumber);
		Ok64("-0x76543210fedcba", -33306621262093498L, .HexNumber);
		Err64(""); Err64("-"); Err64("+"); Err64("0x", .HexNumber); Err64("-0X", .HexNumber);
		Err64("9223372036854775808"); Err64("12a");
		OkU("+9876543210", 9876543210UL);
		OkU("+0xfedcba9876543210", 18364758544493064720UL, .HexNumber);
		ErrU("+"); ErrU("+0x", .HexNumber); ErrU("-1");
		if (!MinMax<int>(Int.MinValue, Int.MaxValue)) sBad++;
		if (!MinMax<int8>(Int8.MinValue, Int8.MaxValue)) sBad++;
		if (!MinMax<uint16>(UInt16.MinValue, UInt16.MaxValue)) sBad++;
		if (!MinMax<uint>(UInt.MinValue, UInt.MaxValue)) sBad++;
		int i = 0;
		decltype(i + 100) j = 123;
		if (typeof(decltype(j)) != typeof(int) || j + 10 != 133) sBad++;
		return sBad;
	}
}
