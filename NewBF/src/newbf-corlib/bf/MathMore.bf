// NewBF corlib: the parts of Math that few programs use. A program that names
// none of them is compiled without this file.
extension Math {
	public const double PI_d = 3.14159265358979323846;
	public const double E_d = 2.7182818284590452354;
	public const float PI_f = 3.14159265358979323846f;
	public const float E_f = 2.7182818284590452354f;
	[LinkName("acosf")] public static extern float Acos(float x);
	[LinkName("acos")] public static extern double Acos(double x);
	[LinkName("asinf")] public static extern float Asin(float x);
	[LinkName("asin")] public static extern double Asin(double x);
	[LinkName("atanf")] public static extern float Atan(float x);
	[LinkName("atan")] public static extern double Atan(double x);
	[LinkName("coshf")] public static extern float Cosh(float x);
	[LinkName("cosh")] public static extern double Cosh(double x);
	[LinkName("sinhf")] public static extern float Sinh(float x);
	[LinkName("sinh")] public static extern double Sinh(double x);
	[LinkName("tanhf")] public static extern float Tanh(float x);
	[LinkName("tanh")] public static extern double Tanh(double x);
	[LinkName("cbrtf")] public static extern float Cbrt(float x);
	[LinkName("cbrt")] public static extern double Cbrt(double x);
	[LinkName("log10f")] public static extern float Log10(float x);
	[LinkName("log10")] public static extern double Log10(double x);
	[LinkName("truncf")] public static extern float Truncate(float x);
	[LinkName("trunc")] public static extern double Truncate(double x);
	public static float RadiansToDegrees(float rad) { return rad * (180.0f / PI_f); }
	public static double RadiansToDegrees(double rad) { return rad * (180.0 / PI_d); }
	public static float DegreesToRadians(float deg) { return deg * (PI_f / 180.0f); }
	public static double DegreesToRadians(double deg) { return deg * (PI_d / 180.0); }
	public static float Distance(float dX, float dY) { return Sqrt(dX * dX + dY * dY); }
	public static float Lerp(float a, float b, float pct) { return a + (b - a) * pct; }
	public static double Lerp(double a, double b, double pct) { return a + (b - a) * pct; }
	public static float SmoothStep(float a, float b, float amount) {
		float n = Min(Max(amount, 0.0f), 1.0f);
		return Lerp(a, b, n * n * (3.0f - 2.0f * n));
	}
	public static int32 DivRem(int32 a, int32 b, out int32 result) { result = a % b; return a / b; }
	public static int64 DivRem(int64 a, int64 b, out int64 result) { result = a % b; return a / b; }
	public static int32 Align(int32 val, int32 align) { return (val + (align - 1)) & ~(align - 1); }
	public static int64 Align(int64 val, int64 align) { return (val + (align - 1)) & ~(align - 1); }
	// N47: ported from upstream's Math.bf (MIT, Copyright (c) 2019 BeefyTech LLC).
	public static float Barycentric(float value1, float value2, float value3, float amount1, float amount2) {
		return value1 + (value2 - value1) * amount1 + (value3 - value1) * amount2;
	}
	public static float CatmullRom(float value1, float value2, float value3, float value4, float amount) {
		double amountSquared = amount * amount;
		double amountCubed = amountSquared * amount;
		return (float)(0.5 * ((2.0 * value2 + (value3 - value1) * amount) +
			((2.0 * value1 - 5.0 * value2 + 4.0 * value3 - value4) * amountSquared) +
			(3.0 * value2 - value1 - 3.0 * value3 + value4) * amountCubed));
	}
	public static float Hermite(float value1, float tangent1, float value2, float tangent2, float amount) {
		double v1 = value1, v2 = value2, t1 = tangent1, t2 = tangent2, s = amount;
		double sCubed = s * s * s;
		double sSquared = s * s;
		if (WithinEpsilon(amount, 0f)) { return value1; }
		if (WithinEpsilon(amount, 1f)) { return value2; }
		return (float)(((2 * v1 - 2 * v2 + t2 + t1) * sCubed) + ((3 * v2 - 3 * v1 - 2 * t1 - t2) * sSquared) + (t1 * s) + v1);
	}
	public static bool WithinEpsilon(float a, float b) { return Abs(a - b) < 1.192092896e-07f; }
}
