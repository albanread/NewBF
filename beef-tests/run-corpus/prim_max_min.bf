// expect: 42
// N27: `int32.MaxValue`, `float.MaxValue` … (upstream MathIntrinsics.bf:72):
// the corlib primitive structs' constants, reached through the keyword or
// the struct name.
using System;

class Program
{
	public static int32 Main()
	{
		int32 a = int32.MaxValue;
		if (a != 2147483647) return 1;
		if (Int32.MinValue != -2147483648) return 2;
		int64 b = int64.MinValue;
		if (b + 1 != -9223372036854775807) return 3;
		uint64 u = uint64.MaxValue;
		if (u + 1 != 0) return 4;
		if (int8.MinValue != -128 || uint8.MaxValue != 255) return 5;
		if (int16.MaxValue != 32767 || uint16.MaxValue != 65535) return 6;
		float f = float.MaxValue;
		if (f < 3.4e38f) return 7;
		float nf = -float.MaxValue;
		if (nf != float.MinValue) return 8;
		double d = double.MaxValue;
		if (d < 1.79e308) return 9;
		return 42;
	}
}
