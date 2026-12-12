// expect: 0
// N37: a `switch` on a String compares its text (it compared addresses, so
// the default always ran); `null` is no String; texts that a `var` or a tuple
// holds; `c ? null : "x"`; `s == null` of either side.
using System;

class Q { public String m = null; public String n; }

class Program
{
	static int32 sBad = 0;
	static void T(StringView n, bool ok) { if (ok) return; sBad++; Console.WriteLine("BAD {}", n); }

	static int F(String s)
	{
		switch (s)
		{
		case "one": return 1;
		case "two", "deux": return 2;
		default: return 0;
		}
	}
	static int V(StringView s)
	{
		switch (s)
		{
		case "one": return 1;
		case "two" when s.Length == 3: return 2;
		default: return 0;
		}
	}
	static String D(String a, String b = null) => b;
	static String C(bool b) { String s = b ? null : "x"; return s; }

	static int32 Main()
	{
		String two = scope .("tw");
		two.Append("o");
		T("switch", F(two) == 2 && F("one") == 1 && F("deux") == 2 && F("x") == 0);
		T("switch view", V(two) == 2 && V("one") == 1 && V("on") == 0);

		String e = null;
		T("null", e == null && e == e && two != e && e != two && e != "x");
		e = "z";
		e = null;
		e ??= "q";
		T("null 2", e == "q");
		let q = scope Q();
		T("null fields", q.m == null && q.n == null && D(two) == null && D(null, null) == null);
		String c = C(false);
		T("choice", C(true) == null && c == "x");

		var s = "two";
		let t = (1, "two");
		T("texts", s == "two" && t.1 == "two" && two == s && s == two && !(two == "on") && s != "tw");
		T("identity", !(two === e));
		let w = two.Length == 3 ? "yes" : "no";
		T("choice 2", w == "yes" && (e ?? "none") == "q");
		two.Clear();
		two.Append(3.5f);
		two.Append(2.25);
		T("append", two == "3.52.25" && !two.IsEmpty);
		return sBad;
	}
}
