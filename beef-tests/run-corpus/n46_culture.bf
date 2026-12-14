// expect: 42
// N46: CultureInfo, the invariant one only, as the provider of numbers and dates;
// a format that is null.
using System;
using System.Globalization;

// What the program says, to be looked at when it is done.
static class Out {
	static String sText = new .() ~ delete _;
	public static void Put<T>(T v) { sText.AppendF("{}", v); }
	public static void Line<T>(T v) { sText.AppendF("{}\n", v); }
	public static void End() { sText.Append('\n'); }
	public static void PutF(StringView f, params Object[] args) { sText.AppendF(f, params args); }
	public static void LineF(StringView f, params Object[] args) { sText.AppendF(f, params args); sText.Append('\n'); }
	public static bool Is(StringView want) {
		if (sText == want) { return true; }
		Console.WriteLine("got:\n{}", sText);
		return false;
	}
}

class Program {
	static int32 Main() {
		CultureInfo c = CultureInfo.InvariantCulture;
		String s = scope .();
		(1234567).ToString(s, "N0", c); s.Append('|');
		(12.5).ToString(s, "0.00", CultureInfo.InvariantCulture); s.Append('|');
		(0.25f).ToString(s, null, CultureInfo.CurrentCulture); s.Append('|');
		((uint8)200).ToString(s, "X", CultureInfo.InvariantCulture); s.Append('|');
		DateTime(2020, 2, 3, 4, 5, 6).ToString(s, "yyyy-MM-dd HH:mm", CultureInfo.InvariantCulture);
		Out.Line(s);
		Out.LineF("<{}>", c.Name);
		Out.Line(c == CultureInfo.CurrentCulture);
		return Out.Is(
		"1,234,567|12.50|0.25|C8|2020-02-03 04:05\n" +
		"<>\n" +
		"True\n") ? 42 : 1;
	}
}
