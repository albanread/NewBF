// expect: 42
// N27 (upstream MathIntrinsics.bf:79): `-0.0f` is negative zero (`-x`
// lowered as `0.0 - x` lost the sign), `!=` is true for NaN (it was LLVM's
// ordered `one`), float/double PositiveInfinity, NegativeInfinity, NaN,
// the IsNaN / IsInfinity / IsFinite / IsNegative properties, and
// BitConverter.Convert<TFrom, TTo>.
using System;

class Program
{
	public static int32 Main()
	{
		float mz = -0.0f;
		if (BitConverter.Convert<float, int32>(mz) >= 0) return 1;
		double dz = 0.0;
		if (BitConverter.Convert<double, int64>(-dz) >= 0) return 2;
		if (BitConverter.Convert<double, int64>(1.0) != 0x3FF0000000000000) return 3;
		float n = Math.Sqrt(-1.0f);
		if (!(n != n)) return 4;
		if (n == n) return 5;
		if (!n.IsNaN) return 6;
		if (!Math.Sqrt(-1.0).IsNaN) return 7;
		if (Math.Sqrt(float.PositiveInfinity) != float.PositiveInfinity) return 8;
		if (Math.Pow(0.0, -1.0) != double.PositiveInfinity) return 9;
		if (!float.NaN.IsNaN) return 10;
		if (!(1.0f).IsFinite || float.NaN.IsFinite) return 11;
		if (!double.NegativeInfinity.IsInfinity) return 12;
		// (N43: a float's is `this < 0`, upstream's; a double's reads the sign.)
		if (mz.IsNegative || !(-dz).IsNegative || (0.0f).IsNegative || !(-1.0f).IsNegative) return 13;
		if (Math.FusedMultiplyAdd(float.PositiveInfinity, 0.0f, 1.0f).IsNaN == false) return 14;
		return 42;
	}
}
