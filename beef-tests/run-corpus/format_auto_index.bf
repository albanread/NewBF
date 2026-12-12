// expect: 1
// N25: `{}` with no index takes the next argument (`"{} {}"` printed the
// first one twice); `{n}` does not move the counter, as upstream. A `$"…"`
// hole of a float or a struct is formatted (it was dropped), and
// `scope $"…"` / `new $"…"` are the interpolated String.
using System;

struct Pt {
	public int32 x;
	public override void ToString(String s) { s.AppendF("Pt({})", x); }
}

class Program {
	public static int32 Main() {
		int32 a = 3;
		int32 b = 4;
		String w = "x";
		String s1 = scope .();
		s1.AppendF("{} {} {}", a, b, w);
		String s2 = scope .();
		s2.AppendF("{1} {0} {}", a, b);
		String s3 = scope .();
		s3.AppendF("[{}|{,3}|{:X}]", a, b, 255);
		Console.WriteLine("{} {}", a, b);
		float f = 1.5f;
		double d = 2.25;
		Pt p = .() { x = 7 };
		String s4 = scope $"{a}+{b}={a + b} {f} {d} {p}";
		String s5 = new $"w{a}";
		bool ok = s1 == "3 4 x" && s2 == "4 3 3" && s3 == "[3|  4|FF]"
			&& s4 == "3+4=7 1.5 2.25 Pt(7)" && s5 == "w3";
		delete s5;
		return ok ? 1 : 0;
	}
}
