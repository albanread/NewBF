// expect: 42
// N27: System.StringView (upstream LocalFunctions.bf:386): a pointer and a
// length. A String converts implicitly, a string literal is viewed in place;
// Length, indexing, ==, sub-views and ToString.
using System;

class Program
{
	struct Counter3
	{
		public int mA, mB, mC;
		public this(int a, int b, int c) { mA = a; mB = b; mC = c; }
		public int Get(StringView a, StringView b) => mA + mB + mC + a.Length + b.Length;
	}

	static int TakeView(StringView v) { return v.Length; }

	public static int32 Main()
	{
		Counter3 c3 = .(1, 2, 3);
		if (c3.Get("ab", "cde") != 11) return 1;
		String s = scope String("hello");
		StringView a = s;
		if (a.Length != 5) return 2;
		if (TakeView(s) != 5) return 3;
		StringView b = "hello";
		if (!(a == b)) return 4;
		if (a != b) return 5;
		StringView c = StringView(s, 1, 3);
		if (c[0] != 'e' || c.Length != 3) return 6;
		String o = scope String();
		c.ToString(o);
		if (o != "ell") return 7;
		StringView e = default;
		if (!e.IsEmpty) return 8;
		return 42;
	}
}
