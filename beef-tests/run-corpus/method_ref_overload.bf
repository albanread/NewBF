// expect: 42
// N27 (upstream MathIntrinsics.bf:23): `=> Math.Pow` of an overloaded
// static method takes the overload whose parameters are the target
// function type's (it took the first, `powf`, for a double signature).
using System;

class Program
{
	static int Twice(int x) { return x * 2; }
	static float Twice(float x) { return x * 3.0f; }

	public static int32 Main()
	{
		function float(float) sqrtFloat = => Math.Sqrt;
		function double(double) sqrtDouble = => Math.Sqrt;
		function double(double, double) powDouble = => Math.Pow;
		function float(float, float, float) fmaFloat = => Math.FusedMultiplyAdd;
		if (sqrtFloat(9.0f) != 3.0f) return 1;
		if (sqrtDouble(16.0) != 4.0) return 2;
		if (powDouble(3.0, 2.0) != 9.0) return 3;
		if (fmaFloat(2.0f, 3.0f, 4.0f) != 10.0f) return 4;
		function float(float) tf = => Twice;
		function int(int) ti = => Twice;
		if (tf(2.0f) != 6.0f) return 5;
		if (ti(5) != 10) return 6;
		return 42;
	}
}
