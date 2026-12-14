// expect: 42
// N46: a null String where a StringView is asked for is an empty one.
using System;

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
	enum Mode { A, B = 4 }
	static void P(String s) { s.Append("<"); }
	static int32 Main() {
		String s = scope .("abc");
		String t = null;
		StringView v = t;
		Out.Line(v.Length);
		s.Append(v);
		Out.Line(s.IndexOf(v));
		Out.Line(s.IndexOf(t));
		Out.Line(s.Contains(t));
		Out.Line(s.StartsWith(t));
		Out.Line(s == t);
		s.Insert(1, t);
		Out.Line(s);
		s.AppendF("{}", t);
		Out.Line(s);
		Out.Line(s.IndexOf(null));
		return Out.Is(
		"0\n" +
		"0\n" +
		"0\n" +
		"True\n" +
		"True\n" +
		"False\n" +
		"abc\n" +
		"abcnull\n" +
		"0\n") ? 42 : 1;
	}
}
