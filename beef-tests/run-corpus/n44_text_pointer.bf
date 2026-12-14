// expect: 0
// N44: a `String` where a `char8*` is wanted is its text, with a 0 behind it
// (it was the address of the object).
using System;

class Keep {
	public char8* mText;
	public this(char8* t) { mText = t; }
	public char8* Text { get => mText; set { mText = value; } }
}

class Program {
	[CLink] static extern uint strlen(char8* s);
	static char8* Of(String s) { return s; }
	static char8* Arrow(String s) => s;
	static int Len(char8* s) { int n = 0; while (s[n] != 0) n++; return n; }

	static int Main() {
		String s = scope String();
		for (int i < 40) s.Append('x');
		char8* p = s;
		if (Len(p) != 40 || strlen(s) != 40) return 1;
		s.Set("abc");
		char8* q = (char8*)s;
		if (Len(q) != 3 || Len(s) != 3 || strlen(Of(s)) != 3 || Len(Arrow(s)) != 3) return 2;
		let keep = scope Keep(s);
		if (StringView(keep.mText) != "abc") return 3;
		s.Append("de");
		keep.Text = s;
		if (StringView(keep.Text) != "abcde") return 4;
		keep.mText = s.Length > 9 ? s : "short";
		if (StringView(keep.mText) != "short") return 5;
		keep.mText = s.Length > 2 ? s : "short";
		if (StringView(keep.mText) != "abcde") return 6;
		String none = null;
		p = none;
		if (p != null) return 7;
		p = scope String();
		if (Len(p) != 0) return 8;
		return 0;
	}
}
