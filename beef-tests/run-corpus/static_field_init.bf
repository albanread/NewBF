// expect: 42
// N4: a `static` field's constant initializer is its starting value (before,
// every static global started at zero). Covers int, negative, bool, float and
// a static read by bare name inside its class.
class Config {
	public static int32 sBase = 30;
	static int64 sNeg = -3;
	static bool sOn = true;
	static double sHalf = 0.5;
	public static int32 Calc() {
		int32 r = sBase + (int32)sNeg;          // 27
		if (sOn)
			r += 10;                            // 37
		r += (int32)(sHalf * 10.0);             // 42
		return r;
	}
}
class Program {
	public static int32 Main() {
		return Config.Calc();
	}
}
