// expect: 42
// N41: a text tool: words, wrapping, justified lines, a table laid out by columns, and a line by line diff.
using System;
using System.Collections;
using System.Diagnostics;

static class TextTools
{
	public enum Align { Left, Right, Centre, Full }

	public static void Wrap(StringView text, int width, Align align, List<String> lines)
	{
		List<StringView> words = scope .();
		int length = 0;
		void Flush(bool last)
		{
			if (words.IsEmpty) return;
			String line = new .();
			int spare = width - length - (words.Count - 1);
			switch (align)
			{
			case .Right: line.Append(' ', spare);
			case .Centre: line.Append(' ', spare / 2);
			case .Full when !last && words.Count > 1:
				int gaps = words.Count - 1;
				for (let w in words)
				{
					if (@w.Index > 0)
						line.Append(' ', 1 + spare / gaps + (@w.Index <= spare % gaps ? 1 : 0));
					line.Append(w);
				}
				lines.Add(line);
				words.Clear();
				length = 0;
				return;
			default:
			}
			line.Join(" ", words.GetEnumerator());
			lines.Add(line);
			words.Clear();
			length = 0;
		}
		for (let word in text.Split(' ', '\n', '\t'))
		{
			if (word.IsEmpty) continue;
			if (length + words.Count + word.Length > width) Flush(false);
			words.Add(word);
			length += word.Length;
		}
		Flush(true);
	}

	public static void Table(String o, params StringView[][] rows)
	{
		int[] wide = scope int[rows[0].Count];
		for (let r in rows)
			for (let c in r)
				wide[@c.Index] = Math.Max(wide[@c.Index], c.Length);
		for (let r in rows)
		{
			for (let c in r)
			{
				String cell = scope .(c);
				if (Int.Parse(c) case .Ok) cell.PadLeft(wide[@c.Index]); else cell.PadRight(wide[@c.Index]);
				o.Append(@c.Index == 0 ? "|" : " ", cell);
			}
			o.Append("|\n");
		}
	}

	public static void Diff(Span<StringView> a, Span<StringView> b, String o)
	{
		int[,] best = scope int[a.Length + 1, b.Length + 1];
		for (int i = a.Length - 1; i >= 0; i--)
			for (int j = b.Length - 1; j >= 0; j--)
				best[i, j] = a[i] == b[j] ? best[i + 1, j + 1] + 1 : Math.Max(best[i + 1, j], best[i, j + 1]);
		int x = 0, y = 0;
		while (x < a.Length || y < b.Length)
		{
			if (x < a.Length && y < b.Length && a[x] == b[y]) { o.AppendF(" {}", a[x]); x++; y++; }
			else if (y == b.Length || x < a.Length && best[x + 1, y] >= best[x, y + 1]) o.AppendF("-{}", a[x++]);
			else o.AppendF("+{}", b[y++]);
		}
	}
}

class Program
{
	static bool Lines(StringView text, int width, TextTools.Align how, String want)
	{
		List<String> lines = scope .();
		defer { ClearAndDeleteItems!(lines); }
		TextTools.Wrap(text, width, how, lines);
		String got = scope .();
		got.Join("/", lines.GetEnumerator());
		if (got == want) return true;
		Console.WriteLine("\"{}\"", got);
		return false;
	}

	public static int32 Main()
	{
		int bad = 0;
		String t = "the quick brown  fox jumps\nover the lazy dog";
		if (!Lines(t, 12, .Left, "the quick/brown fox/jumps over/the lazy dog")) bad++;
		if (!Lines(t, 12, .Right, "   the quick/   brown fox/  jumps over/the lazy dog")) bad++;
		if (!Lines(t, 16, .Full, "the  quick brown/fox  jumps  over/the lazy dog")) bad++;
		if (!Lines(t, 13, .Centre, "  the quick/  brown fox/ jumps over/the lazy dog")) bad++;
		String o = scope .();
		TextTools.Table(o, scope .("name", "n"), scope .("ab", "12"), scope .("c", "7"));
		if (o != "|name n |\n|ab   12|\n|c     7|\n") { Console.WriteLine(o); bad++; }
		o.Clear();
		TextTools.Diff(scope StringView[]("a", "b", "c", "d"), scope StringView[]("a", "c", "x", "d"), o);
		if (o != " a-b c+x d") { Console.WriteLine(o); bad++; }
		return bad == 0 ? 42 : (.)bad;
	}
}
