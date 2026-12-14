// expect: 42
// N43: `n + 1` of an `int? n` is an `int?` wherever it is written; what is not
// there is not divided by. Constructors of a `String`, `is` of a literal.
using System;
using System.Collections;

namespace System {
	extension String {
		// Without `: this()`: the parts are there before its body.
		public this(int a, bool b) { Append(scope $"{a}{b}"); }
	}
}

class Parts {
	public String mText = new String() ~ delete _;
	public this(StringView one) { mText.Append("one ", one); }
	public this(String text, int times) { for (int i < times) mText.Append(text); }
	public this(params StringView[] all) { for (let x in all) mText.Append("[", x, "]"); }
}

class Program {
	static String sOut = new String() ~ delete _;
	static void Put<T>(T a) { sOut.AppendF("{}:{} ", typeof(T), a); }
	static void Is(StringView want) {
		if (sOut != want) { Console.WriteLine("got  {}", sOut); Console.WriteLine("want {}", want); sFailed++; }
		sOut.Clear();
	}
	static int sFailed;
	static int? Four() => 4;

	static int Main() {
		int? n = 17;
		int? none = null;
		int32 small = 2;
		float? f = 17;
		Put(n + 1); Put(n * n); Put(Four() - 1); Put(small + n); Put(none + 1);
		Is("int?:18 int?:289 int?:3 int?:19 int?:null ");
		Put(n / 3); Put(n % 5); Put(n << 2); Put(n >> 1); Put(n & 1); Put(n | 8);
		Is("int?:5 int?:2 int?:68 int?:8 int?:1 int?:25 ");
		Put(n / none); Put(none / n); Put(none % n); Put(f / 2); Put(2 * f);
		Is("int?:null int?:null int?:null float?:8.5 float?:34 ");
		n /= 2; n <<= 1; n %= 7; f /= 2;
		Put(n); Put(f); Put((none + 1) ?? 9);
		Is("int?:2 float?:8.5 int:9 ");

		Put(5 is int); Put(2.5f is double); Put("a" is String); Put('a' is char8);
		Is("bool:True bool:False bool:True bool:True ");

		StringView view = "view";
		String text = "text";
		Span<char8> span = view;
		sOut.Append(scope String("a", "b", "cd"), scope String(view, text), scope String(span), scope String(7, true));
		Is("abcdviewtextview7True");
		let one = scope Parts("x");
		let two = scope Parts("ab", 2);
		let three = scope Parts("x", "y", text);
		sOut.Append(one.mText, " ", two.mText, " ", three.mText);
		Is("one x abab [x][y][text]");
		return sFailed == 0 ? 42 : 1;
	}
}
