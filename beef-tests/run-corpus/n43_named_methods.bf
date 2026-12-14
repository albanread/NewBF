// expect: 42
// N43: `scope => Make<int>` of a generic method, `??` and `??=` of delegates,
// `params` of an array that another overload's `Span` takes.
using System;
using System.Collections;

namespace Shop { struct List<T> { public T mOnly; public int Tag => 1; } }

namespace Other
{
	using Shop;
	class User { public static int Tag() { List<char8> l = .(); l.mOnly = 'a'; return l.Tag; } }
}

class Names
{
	public int J(StringView s, params StringView[] v) => 100 + v.Count;
	public int J(StringView s, Span<String> v) => 200 + v.Length;
}

class Program
{
	static int Twice<T>(T a) where T : operator T + T, operator explicit int => (int)(a + a);
	static int Eight() => 8;

	static int Main()
	{
		int bad = 0;
		delegate int(int) d = scope => Twice<int>;
		if (d(2) != 4) bad++;
		d = scope => Twice;
		if (d(3) != 6) bad++;
		delegate int(float) f = scope => Program.Twice;
		if (f(1.5f) != 3) bad++;

		function int() a = null;
		a = a ?? () => 4;
		if (a() != 4) bad++;
		delegate int() b = null;
		delegate int() c = b ?? scope => Eight;
		if (c() != 8) bad++;
		c = c ?? scope () => 1;
		if (c() != 8) bad++;
		b ??= scope () => 5;
		b ??= scope () => 6;
		if (b() != 5) bad++;

		String[] words = scope .("x", "y");
		StringView[] views = scope .("x", "y", "z");
		let names = scope Names();
		if (names.J("-", params words) != 202 || names.J("-", params views) != 103 || names.J("-", words) != 202) bad++;
		let s = scope String();
		s.Join("-", params words);
		if (s != "x-y") bad++;

		let pair = int[](7, 9);
		if (pair.Count != 2 || pair[1] != 9 || sizeof(decltype(pair)) != 16) bad++;
		if (Other.User.Tag() != 1) bad++;
		return bad == 0 ? 42 : bad;
	}
}
