// expect: 0
// N37: a character and a number make a character, two characters apart are a
// number, `c.ToUpper` is a character in text; `{}` without an argument has
// `{{` and `}}` beside it.
using System;

class Program
{
	static int32 sBad = 0;
	static void T(String got, StringView want)
	{
		if (got != want) { sBad++; Console.WriteLine("got {} want {}", got, want); }
		got.Clear();
	}

	static int32 Main()
	{
		char8 c = 'q';
		int i = 3;
		String s = scope .();
		s.AppendF("{} {} {} {}", c + 1, 1 + c, c - 1 - 'a', 'a' + i);
		T(s, "r r 15 d");
		let e = c + 1;
		char8 d = '0' + i;
		s.Append(e);
		s.Append('a' + i);
		s.Append(d);
		T(s, "rd3");
		s.AppendF($"{'a'.ToUpper} {c.ToUpper} {'X'.ToLower} {'z' - 'a'}");
		T(s, "A Q x 25");
		int k = (int)'-' - 48;
		s.AppendF("{} {{}} {,3:X}", k, 10);
		T(s, "-3 {}   A");
		c += 2;
		c++;
		s.Append(c);
		T(s, "t");
		return sBad;
	}
}
