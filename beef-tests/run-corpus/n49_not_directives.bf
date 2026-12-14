// expect: 15
// N49: a `#` in a text, a character or a comment.
using System;
class Program
{
	/*
#if NO
	*/
	public static int32 Main()
	{
		int32 r = 0;
		String s = """
			#if NO
			#endif
			""";
		if (s.StartsWith("#if NO") && s.EndsWith("#endif")) r |= 1;
		// #error no
		char8 c = '#';
		if (c == (char8)35) r |= 2;
		if (scope $"#{r}#"  == "#3#") r |= 4;
		String t = "#else"; if (t.Length == 5) r |= 8;
		return r;
	}
}
