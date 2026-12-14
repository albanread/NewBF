// expect: 42
// N43: an array made in the call is the whole of a `params`, as one with a
// name is; an extension method takes `params` and default values; `.Name`
// goes to the overload whose type has it.
using System;
using System.Collections;

static class Ext
{
	public static int Any(this StringView s, params char8[] which)
	{
		int n = 0;
		for (let c in s.RawChars) for (let w in which) if (c == w) n++;
		return n;
	}
	public static int Times(this int v, int by = 2, int plus = 1) => v * by + plus;
	public static void AddAll(this ref int v, params int[] all) { for (let a in all) v += a; }
	public static int Total(this String s, int k, params Span<int> all) { int t = s.Length * k; for (let a in all) t += a; return t; }
}

enum Colour { Red, Blue }
struct Point { public int x, y; public this(int a, int b) { x = a; y = b; } public static Point One => .(1, 1); }

class Program
{
	static int[] sSeven = new int[7] ~ delete _;

	static int Count(params int[] all) => all.Count;
	static int Spans(params Span<int> all) => all.Length;
	static int Objects(params Object[] all) => all.Count;

	static int F(Point p, Colour c) => p.x * 10 + p.y;
	static int F(int n, Point p) => 100 + p.y;
	static int F(String s, Colour c) => 200 + (int)c;
	static int F(char8[] s, StringSplitOptions o) => 300 + s.Count * 10 + (int)o;
	static int F(char8 s, int n) => 400;

	static int Main()
	{
		int bad = 0;
		void Want(int have, int want, int line = Compiler.CallerLineNum)
		{
			if (have != want) { Console.WriteLine("line {}: {} and not {}", line, have, want); bad++; }
		}
		Want(Count(scope int[](1, 2)), 2); Want(Count(scope int[5]), 5); Want(Count(1, 2, 3), 3);
		Want(Count(sSeven), 7); Want(Count(), 0);
		bool yes = true;
		Want(Count(yes ? sSeven : null), 7);
		let some = yes ? sSeven : null;
		Want(some.Count, 7);
		Want(Spans(scope int[](1, 2, 3)), 3);
		Object[] two = scope .("a", null);
		Want(Objects(two), 2); Want(Objects(scope Object[](null, null, null)), 3); Want(Objects("a", 5), 2);

		StringView v = "a,b;c,d";
		Want(v.Any(',', ';'), 3); Want(v.Any(), 0); Want(v.Any(scope char8[]('a', 'b')), 2);
		Want((5).Times(), 11); Want((5).Times(3), 16); Want((5).Times(3, 4), 19);
		int n = 1;
		n.AddAll(2, 3, 4); Want(n, 10);
		Want("abc".Total(2, 1, 1, 1), 9); Want("abc".Total(2), 6);

		Want(F(.(3, 4), .Blue), 34); Want(F(.One, .Red), 11); Want(F(1, .One), 101);
		Want(F("s", .Blue), 201);
		Want(F(scope char8[]('a', 'b'), .RemoveEmptyEntries), 321);
		let words = scope String();
		for (let w in "a b,,c".Split(char8[?](' ', ','), .RemoveEmptyEntries)) words.AppendF("[{}]", w);
		Want(words == "[a][b][c]" ? 1 : 0, 1);
		words.Clear();
		for (let w in "a b,,c".Split(scope char8[](' ', ','), 3)) words.AppendF("[{}]", w);
		Want(words == "[a][b][,c]" ? 1 : 0, 1);
		return bad == 0 ? 42 : 1;
	}
}
