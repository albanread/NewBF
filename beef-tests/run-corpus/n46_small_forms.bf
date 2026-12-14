// expect: 42
// N46: for (let (a, (b, c)) in l), o is int*, and n + Mode.B, which is a Mode.
using System;
using System.Collections;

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
	enum Mode { A, B = 4, C }
	static int32 Main() {
		int n = 2;
		List<(int, (int, String))> l = scope .();
		l.Add((1, (2, "x")));
		l.Add((3, (4, "y")));
		for (let (a, (b, c)) in l) Out.LineF("{} {} {}", a, b, c);
		for (var (a, (b, c)) in l) { a += b; Out.LineF("{} {}", a, c); }
		for (let (a, (b, _)) in l)
		{
			if (b == 2) continue;
			Out.Line(b);
		}
		int x = 7;
		Object o = scope box &x;
		Out.Line(o is int*);
		Out.Line(o is int);
		Out.Line((o is int32*) ? 1 : 2);
		if (o is int* && n == 2) Out.Line("both");
		{
			int n = 1;
			Out.Line(Mode.B + n);
			Out.Line(n + Mode.B);
			Out.Line(1 + Mode.B);
			Out.Line(Mode.B + 1);
			Out.Line(Mode.C - 1);
			var m = n + Mode.B;
			Out.Line(m);
		}
		return Out.Is(
		"1 2 x\n" +
		"3 4 y\n" +
		"3 x\n" +
		"7 y\n" +
		"4\n" +
		"True\n" +
		"False\n" +
		"2\n" +
		"both\n" +
		"C\n" +
		"C\n" +
		"C\n" +
		"C\n" +
		"B\n" +
		"C\n") ? 42 : 1;
	}
}
