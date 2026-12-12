// expect: 0
// N34: the format and alignment of an interpolated-string hole (they used to
// be dropped), the "R" float format, and float parsing that rounds once.
using System;

class Program {
	static bool Round(float v, StringView text) {
		String s = scope .();
		v.ToString(s, "R", null);
		return s == text && (float)float.Parse(s) == v;
	}
	static bool Round(double v, StringView text) {
		String s = scope .();
		v.ToString(s, "R", null);
		return s == text && (double)double.Parse(s) == v;
	}

	public static int32 Main() {
		int n = 300;
		double d = 2.0 / 3;
		if (scope $"{n:X}|{n:X6}|{d:F2}|{n,6}|{n,-6}|{d,8:F3}|{(n > 2 ? 1 : 0)}" != "12C|00012C|0.67|   300|300   |   0.667|1") { return 1; }
		if (scope $"{"ab",4}|{'c',-3}|{true,5}" != "  ab|c  | true") { return 2; }
		String s = scope .();
		s.AppendF($"{n + 1:X}{n:x}");
		if (s != "12D12c") { return 3; }
		if (!Round(0.1f, "0.1") || !Round(1234567.0f, "1234567") || !Round(12345678.0f, "1.2345678e+07")) { return 4; }
		if (!Round(0.00001f, "1e-05") || !Round(float.Epsilon, "1e-45") || !Round(float.NegativeZero, "-0")) { return 5; }
		if (!Round(1e15, "1000000000000000") || !Round(1e16, "1e+16") || !Round(double.Epsilon, "5e-324")) { return 6; }
		if ((float)float.Parse("33554450.000000000000001") != 33554452.0f) { return 7; }
		s.Clear();
		(1e70).ToString(s, "F2");
		if (s.Length != 74) { return 8; }
		// `Parse` takes a StringView; a literal only a uint64 holds is one.
		StringView sv = "x-17,2.5";
		if ((int32)int32.Parse(sv.Substring(1, 3)) != -17 || (double)double.Parse(sv.Substring(5)) != 2.5) { return 9; }
		uint64 u = 9223372586610589697UL;
		if ((float)9223372586610589697UL != (float)u || (float)u < 0) { return 10; }
		return 0;
	}
}
