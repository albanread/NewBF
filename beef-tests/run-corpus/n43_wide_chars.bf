// expect: 42
// N43: `'é'` is a `char16` and `'😀'` a `char32`, as upstream, and they print
// as the characters they are, wherever they are put.
using System;
using System.Collections;

class Program
{
	const char32 cEur = '€';
	static int Size(char8 c) => 1;
	static int Size(char16 c) => 2;
	static int Size(char32 c) => 4;
	static void Put(Object o, String s) { o.ToString(s); }
	static char32 Next(char32 c) => c + 1;
	static int Kind(char32 c)
	{
		switch (c)
		{
		case 'é': return 1;
		case '€', '😀': return 2;
		case 'a'...'z': return 3;
		default: return 0;
		}
	}

	static int Main()
	{
		if (Size('a') != 1 || Size('é') != 2 || Size('\u{e9}') != 2 || Size('€') != 2 || Size('😀') != 4 || Size('\xE9') != 1) return 1;
		let s = scope String();
		let e = 'é';
		s.Append('é');
		s.Append(e);
		s.Append(e, 2);
		s.Append('€');
		s.AppendF("{}{}{}", e, '€', cEur);
		Put('é', s);
		Put(e, s);
		e.ToString(s);
		Console.WriteLine(s);
		if (s != "éééé€é€€ééé") return 2;
		Console.Write('é');
		Console.WriteLine(e);
		if (Kind('é') != 1 || Kind('€') != 2 || Kind('😀') != 2 || Kind('q') != 3 || Kind('è') != 0) return 3;

		char32[] all = scope .('é', 'a', '€');
		let list = scope List<char32>() { 'é', 'b' };
		(char16 c, int n) pair = ('é', 1);
		s.Clear();
		for (let c in all) s.Append(c);
		for (let c in list) s.Append(c);
		s.Append(pair.c);
		s.Append(Next('é'));
		if (s != "éa€ébéê" || 'é' - 'a' != 136) return 4;

		if (!s.StartsWith('é') || s.StartsWith('e') || !s.EndsWith('ê') || s.EndsWith('é')) return 5;
		StringView v = "éa";
		if (!v.StartsWith('é') || !v.EndsWith('a')) return 6;
		s.Set("x");
		s.Insert(0, 'é');
		s.Insert(1 + 1, '€', 2);
		s.PadLeft(10, 'ü');
		if (s != "üé€€x") return 7;
		Console.WriteLine(s);
		return 42;
	}
}
