// expect: 42
// N41: a small Markdown to HTML writer: blocks by a state enum, spans by recursion, text built with views.
using System;
using System.Collections;

class Writer
{
	enum Block { None, Para, List, Quote, Code }
	append String mOut;
	Block mBlock;

	public StringView Text => mOut;

	static (StringView open, StringView close) Tags(Block b)
	{
		switch (b)
		{
		case .Para: return ("<p>", "</p>");
		case .List: return ("<ul>", "</ul>");
		case .Quote: return ("<blockquote>", "</blockquote>");
		case .Code: return ("<pre>", "</pre>");
		case .None: return default;
		}
	}

	void Enter(Block b)
	{
		if (mBlock == b) return;
		mOut.Append(Tags(mBlock).close);
		mOut.Append(Tags(b).open);
		mBlock = b;
	}

	static void Escape(StringView s, String o)
	{
		for (let c in s.RawChars)
		{
			switch (c)
			{
			case '<': o.Append("&lt;");
			case '>': o.Append("&gt;");
			case '&': o.Append("&amp;");
			case .. 'z' when c < ' ': o.Append('?');
			default: o.Append(c);
			}
		}
	}

	void Spans(StringView s)
	{
		var s;
		while (!s.IsEmpty)
		{
			int at = s.IndexOfAny(scope char8[]('*', '`', '['));
			if (at < 0) { Escape(s, mOut); return; }
			Escape(s[0..<at], mOut);
			s.Adjust(at);
			if (s.StartsWith("**") && s.IndexOf("**", 2) > 0)
			{
				int end = s.IndexOf("**", 2);
				mOut.Append("<b>");
				Spans(s[2..<end]);
				mOut.Append("</b>");
				s.Adjust(end + 2);
			}
			else if (s[0] == '[')
			{
				int close = s.IndexOf("](");
				int end = close < 0 ? -1 : s.IndexOf(')', close);
				if (end < 0) { mOut.Append('['); s.Adjust(1); continue; }
				mOut.AppendF($"<a href=\"{s.Substring(close + 2, end - close - 2)}\">");
				Spans(s.Substring(1, close - 1));
				mOut.Append("</a>");
				s.Adjust(end + 1);
			}
			else
			{
				char8 mark = s[0];
				int end = s.IndexOf(mark, 1);
				if (end < 0) { mOut.Append(mark); s.Adjust(1); continue; }
				StringView tag = mark == '`' ? "code" : "i";
				mOut.AppendF("<{0}>{1}</{0}>", tag, s[1..<end]);
				s.Adjust(end + 1);
			}
		}
	}

	public void Line(StringView text)
	{
		if (mBlock == .Code || text == "```")
		{
			if (text == "```") Enter(mBlock == .Code ? .None : .Code);
			else { Escape(text, mOut); mOut.Append('\n'); }
			return;
		}
		StringView t = text;
		t.TrimEnd();
		if (t.IsEmpty) { Enter(.None); return; }
		int level = 0;
		while (level < t.Length && t[level] == '#') level++;
		if (level > 0 && t[level] == ' ')
		{
			Enter(.None);
			mOut.Append("<h", level.ToString(.. scope .()), ">");
			Spans(t.Substring(level + 1));
			mOut.AppendF("</h{}>", level);
		}
		else if (t.StartsWith("- "))
		{
			Enter(.List);
			mOut.Append("<li>");
			Spans(t[2...]);
			mOut.Append("</li>");
		}
		else if (t.StartsWith('>'))
		{
			Enter(.Quote);
			Spans(t.Substring(1)..TrimStart());
		}
		else
		{
			if (mBlock == .Para) mOut.Append(' ');
			Enter(.Para);
			Spans(t);
		}
	}
	public void End() => Enter(.None);
}

class Program
{
	static bool Is(String text, String want)
	{
		Writer w = scope .();
		for (let line in text.Split('\n')) w.Line(line);
		w.End();
		if (w.Text == want) return true;
		Console.WriteLine("{}\n{}", w.Text, want);
		return false;
	}
	public static int32 Main()
	{
		int bad = 0;
		if (!Is("# One *two*\ntext a<b\nmore **bo*l*d**  \n\n- x\n- `y`", "<h1>One <i>two</i></h1><p>text a&lt;b more <b>bo<i>l</i>d</b></p><ul><li>x</li><li><code>y</code></li></ul>")) bad++;
		if (!Is("> see [the *page*](a/b)\n```\nif (a & b) **\n```\n2 * 3", "<blockquote>see <a href=\"a/b\">the <i>page</i></a></blockquote><pre>if (a &amp; b) **\n</pre><p>2 * 3</p>")) bad++;
		return bad == 0 ? 42 : (.)bad;
	}
}
