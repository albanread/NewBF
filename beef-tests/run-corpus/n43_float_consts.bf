// expect: 42
// N43: constants of divided literals (NaN was 0 without a second reading of
// the corlib), the smallest integers, and what a float says of itself.
using System;
using System.IO;

class Watched : MemoryStream
{
	public static int sGone;
	public ~this() { sGone++; }
}

class Program
{
	const float cThird = 1 / 4f;
	static double sNeg = -(1.5) * +2;
	const float cNested = -(-(1.5f)) / 2;
	const int cWhole = 1 / 2;

	static int sGood, sAll;
	static void Is(bool b) { sAll++; if (b) sGood++; else Console.WriteLine("wrong: {}", sAll); }

	static int Main()
	{
		Is(cThird == 0.25f);
		Is(sNeg == -3);
		Is(cNested == 0.75f);
		Is(cWhole == 0);
		Is(float.NaN.IsNaN && double.NaN.IsNaN);
		Is(float.PositiveInfinity > float.MaxValue && double.NegativeInfinity < double.MinValue);
		Is(int.MinValue < 0 && int64.MinValue + 1 == -int64.MaxValue);

		float z = -0.0f;
		double d = -0.0;
		Is(!z.IsNegative && d.IsNegative);
		float inf = float.PositiveInfinity;
		Is(inf.IsPositiveInfinity && !inf.IsNegativeInfinity && (-inf).IsNegativeInfinity);
		float tiny = 1e-40f, small = 1e-37f, nan = float.NaN;
		Is(tiny.IsSubnormal && !small.IsSubnormal && !z.IsSubnormal && !nan.IsSubnormal);
		double dt = -4.9406564584124654E-324, di = double.NegativeInfinity;
		Is(dt.IsSubnormal && !di.IsSubnormal && di.IsNegativeInfinity);

		let reader = scope StreamReader(new Watched());
		reader.Dispose();
		Is(Watched.sGone == 1);
		return sGood == sAll ? 42 : 1;
	}
}
