// expect: 42
// N46: generic methods of an enum whose cases have no values.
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
	enum Mode { A, B = 4, C;
		const int cTen = 10;
		public T Pick<T>(T a, T b) { return this == .A ? a : b; }
		public static T Twice<T>(T a) where T : operator T + T { return a + a; }
		public int Number { get { return (int)this + cTen; } }
		public bool Last() { return this == C; }
		public String Say<T>(String s, T v)
		{
			// Bare names of the enum's own.
			Mode Other = B;
			if (Last()) s.Append("last ");
			s.AppendF("{} {} {} {}", v, Number, cTen, Other);
			return Pick(s, null) ?? s;
		}
		public int Both(int a) { return Pick(a, a + 1) + Twice(a); }
	}
	extension Mode { public int Plus<T>(T v) where T : operator explicit int { return 0; } }
	static void Use<T>(Mode m, T v) { T p = m.Pick(v, default); Out.Line(p); }
	static int32 Main() {
		Mode m = .B;
		Out.Line(m.Pick(1, 2));
		Out.Line(m.Pick("a", "b"));
		Out.Line(m.Pick<int>(3, 4));
		Out.Line(Mode.Twice(4));
		Out.Line(Mode.Twice<float>(1.5f));
		Out.Line(Program.Mode.Twice(5));
		Out.Line(Mode.C.Say(scope String(), 2.5));
		Out.Line(m.Both(6));
		Out.Line(Mode.A.Both(6));
		Use(Mode.A, 8);
		return Out.Is(
		"2\n" +
		"b\n" +
		"4\n" +
		"8\n" +
		"3\n" +
		"10\n" +
		"last 2.5 15 10 B\n" +
		"19\n" +
		"18\n" +
		"8\n") ? 42 : 1;
	}
}
