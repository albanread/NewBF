// expect: 0
// N34: a `"""` literal's lines lose the indentation of its closing line; the
// line breaks next to the delimiters are not content. Escapes `\x41`,
// `\u{e9}`, `\a`, `\b`, `\f` and `\v`.
using System;

class Program {
	public static int32 Main() {
		int32 bad = 0;
		int n = 5;
		String s = """
			ab

			  c\t"q" \x41
			""";
		if (s != "ab\n\n  c\t\"q\" A") { bad |= 1; }
		String t = scope $"""
			n={n}
			  {{z}}
			""";
		if (t != "n=5\n  {z}") { bad |= 2; }
		String e = """
			""";
		if (e.Length != 0) { bad |= 4; }
		String raw = @"""
			a\n
			""";
		if (raw != "a\\n") { bad |= 8; }
		String one = """x"y""";
		if (one.Length != 3) { bad |= 16; }
		String u = "\u{e9}", v = "\a\b\f\v";
		if (u.Length != 2 || v.Length != 4) { bad |= 32; }
		if ((int32)'\x41' != 65 || (int32)'\v' != 11) { bad |= 64; }
		return bad;
	}
}
