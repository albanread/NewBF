// expect: 0
// N20: an `f`-suffixed literal is a `float`: `g == 1.2f` holds for a
// `float g = 1.2f` (the literal was a `double`, so the compare widened g and
// failed), and it formats as a float (`0.1`).
class Program {
	public static int32 Main() {
		int bad = 0;
		float g = 1.2f;
		if (g != 1.2f) { bad |= 1; }
		int32 x = 0;
		*((float*)&x) = 1.2f;
		if (*((float*)&x) != 1.2f) { bad |= 2; }
		double d = 1.2f;
		if (d == 1.2) { bad |= 4; }
		String s = scope .();
		s.AppendF("{0} {1}", 0.1f, 0.1);
		if (!s.Equals("0.1 0.1")) { bad |= 8; }
		return (int32)bad;
	}
}
