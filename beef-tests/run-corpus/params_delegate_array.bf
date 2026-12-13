// expect: 0
// N41: `params` in a delegate or a function type: the arguments are gathered
// where it is called.
using System;

class Program {
	delegate int SumOf(params Span<int> xs);
	delegate int SumArr(params int[] xs);
	delegate void Log(String into, String format, params Object[] args);
	class Holder { public SumArr mSum ~ delete _; }

	static int OfSpan(params Span<int> xs) { int t = 0; for (let x in xs) { t = t * 10 + x; } return t; }
	static int OfArray(params int[] xs) { int t = 0; for (let x in xs) { t = t * 10 + x; } return t; }
	static int Use(delegate int(params int[] xs) f) { return f(1, 2) + f(); }
	static void Write(String into, String format, params Object[] args) { into.AppendF(format, params args); }

	public static int32 Main() {
		int32 bad = 0;
		SumOf a = scope => OfSpan;
		if (a(1, 2, 3) != 123 || a() != 0) { bad |= 1; }
		SumArr b = scope => OfArray;
		if (b(1, 2, 3) != 123 || b() != 0 || b(7) != 7) { bad |= 2; }
		int[] given = scope .(3, 4);
		if (b(params given) != 34 || b(given) != 34) { bad |= 4; }
		if (Use(scope => OfArray) != 12) { bad |= 8; }
		function int(params int[] xs) f = => OfArray;
		if (f(4, 5) != 45) { bad |= 16; }
		Holder h = scope .();
		h.mSum = new => OfArray;
		if (h.mSum(6, 7) != 67) { bad |= 32; }
		String text = scope .();
		Log log = scope => Write;
		log(text, "{} {} {};", 1, "two", 3.5);
		log(text, "none");
		if (text != "1 two 3.5;none") { bad |= 64; }
		delegate int(String name, params int[] xs) own = scope (name, xs) => name.Length * 100 + xs.Count;
		if (own("abc") != 300 || own("ab", 5, 6, 7) != 203) { bad |= 128; }
		// A lambda that reads a property named like a method.
		delegate int() len = scope () => text.Length;
		if (len() != 14) { bad |= 256; }
		return bad;
	}
}
