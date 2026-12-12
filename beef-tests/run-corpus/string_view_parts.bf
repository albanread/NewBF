// expect: 0
// N34: StringView's parts and searches, none of which copies: Substring,
// IndexOf, Trim, Split, a settable Length.
using System;

class Program {
	public static int32 Main() {
		String s = scope String("  alpha, beta,,gamma ");
		StringView v = s;
		v.Trim();
		if (v.Length != 18 || v[0] != 'a') { return 1; }
		int n = 0;
		String joined = scope .();
		for (var part in v.Split(',')) {
			part.Trim();
			joined.AppendF("[{}]", part);
			n++;
		}
		if (n != 4 || joined != "[alpha][beta][][gamma]") { return 2; }
		if (v.IndexOf(',') != 5 || v.IndexOf("beta") != 7 || v.LastIndexOf(',') != 12) { return 3; }
		if (!v.StartsWith("alpha") || !v.EndsWith("gamma") || v.Contains("delta") || !v.Contains('g')) { return 4; }
		StringView a = v.Substring(0, 5);
		a.Length--;
		if (a != "alph" || !a.Equals("ALPH", true) || a.Equals("ALPH")) { return 5; }
		StringView none = "";
		n = 0;
		for (let part in none.Split(',')) { n += 1 + part.Length; }
		return n == 1 ? 0 : 6;
	}
}
