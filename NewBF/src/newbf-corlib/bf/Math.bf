// NewBF corlib — System.Math (a slice). Static integer helpers; the real
// floating-point + generic surface arrives with the full corlib port.
// (Top-level for now — namespaces are folded in later; see docs/STDLIB.md.)
class Math {
	public static int32 Abs(int32 x) { if (x < 0) { return -x; } return x; }
	public static int32 Max(int32 a, int32 b) { if (a > b) { return a; } return b; }
	public static int32 Min(int32 a, int32 b) { if (a < b) { return a; } return b; }
	public static int32 Clamp(int32 v, int32 lo, int32 hi) { return Min(Max(v, lo), hi); }
	public static int32 Sign(int32 x) { return x < 0 ? -1 : (x > 0 ? 1 : 0); }
	public static float Max(float a, float b) { return a > b ? a : b; }
	public static float Min(float a, float b) { return a < b ? a : b; }
	public static float Clamp(float v, float lo, float hi) { return Min(Max(v, lo), hi); }
	public static int32 Sign(float x) { return x < 0 ? -1 : (x > 0 ? 1 : 0); }
	public static int64 Abs(int64 x) { if (x < 0) { return -x; } return x; }
	public static int64 Max(int64 a, int64 b) { if (a > b) { return a; } return b; }
	public static int64 Min(int64 a, int64 b) { if (a < b) { return a; } return b; }
	public static int64 Clamp(int64 v, int64 lo, int64 hi) { return Min(Max(v, lo), hi); }
	public static int32 Sign(int64 x) { return x < 0 ? -1 : (x > 0 ? 1 : 0); }
	public static double Max(double a, double b) { return a > b ? a : b; }
	public static double Min(double a, double b) { return a < b ? a : b; }
	public static double Clamp(double v, double lo, double hi) { return Min(Max(v, lo), hi); }
	public static int32 Sign(double x) { return x < 0 ? -1 : (x > 0 ? 1 : 0); }
	public static float Abs(float x) { return x < 0 ? -x : x; }
	public static double Abs(double x) { return x < 0 ? -x : x; }
	// N11: libm floor (C's math library; libSystem on macOS, musl on Linux).
	[LinkName("sqrtf")] public static extern float Sqrt(float x);
	[LinkName("sqrt")] public static extern double Sqrt(double x);
	[LinkName("powf")] public static extern float Pow(float x, float y);
	[LinkName("pow")] public static extern double Pow(double x, double y);
	[LinkName("fmaf")] public static extern float FusedMultiplyAdd(float x, float y, float z);
	[LinkName("fma")] public static extern double FusedMultiplyAdd(double x, double y, double z);
	[LinkName("floorf")] public static extern float Floor(float x);
	[LinkName("floor")] public static extern double Floor(double x);
	[LinkName("ceilf")] public static extern float Ceiling(float x);
	[LinkName("ceil")] public static extern double Ceiling(double x);
	[LinkName("roundf")] public static extern float Round(float x);
	[LinkName("round")] public static extern double Round(double x);
	[LinkName("sinf")] public static extern float Sin(float x);
	[LinkName("sin")] public static extern double Sin(double x);
	[LinkName("cosf")] public static extern float Cos(float x);
	[LinkName("cos")] public static extern double Cos(double x);
	[LinkName("tanf")] public static extern float Tan(float x);
	[LinkName("tan")] public static extern double Tan(double x);
	[LinkName("atan2f")] public static extern float Atan2(float y, float x);
	[LinkName("atan2")] public static extern double Atan2(double y, double x);
	[LinkName("expf")] public static extern float Exp(float x);
	[LinkName("exp")] public static extern double Exp(double x);
	[LinkName("logf")] public static extern float Log(float x);
	[LinkName("log")] public static extern double Log(double x);
}
