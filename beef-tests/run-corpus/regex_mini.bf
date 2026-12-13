// expect: 42
// N41: a small pattern matcher: compiled to nodes in one list, matched by a set of states, with captures of text.
using System;
using System.Collections;

class Pattern
{
	enum Kind { Char, Any, Set, Split, Match, Start, End }
	struct Node
	{
		public Kind mKind;
		public char8 mChar;
		public int32 mNext = -1, mOther = -1;
		public (char8 lo, char8 hi)[4] mRanges;
		public int8 mRangeCount;
		public bool mNot;

		public bool Takes(char8 c)
		{
			switch (mKind)
			{
			case .Char: return c == mChar;
			case .Any: return c != '\n';
			case .Set:
				bool hit = false;
				for (int i < mRangeCount)
					hit |= c >= mRanges[i].lo && c <= mRanges[i].hi;
				return hit != mNot;
			default: return false;
			}
		}
	}

	public enum Error { case BadSet(int at); case Nothing(char8 what, int at); case Open(int at); }

	List<Node> mNodes = new .() ~ delete _;
	int32 mStart;
	StringView mText;
	int mAt;
	Result<void, Error> mState = .Ok;

	struct Part { public int32 mIn; public List<int32*> mOuts; }

	public static Result<Pattern, Error> Compile(StringView text)
	{
		Pattern p = new .();
		p.mText = text;
		p.mNodes.Reserve(text.Length * 2 + 2);
		List<int32> ends = scope .();
		let start = p.Alternatives(ends);
		if (p.mState case .Err(let e))
		{
			delete p;
			return .Err(e);
		}
		if (p.mAt < text.Length)
		{
			int at = p.mAt;
			delete p;
			return .Err(.Open(at));
		}
		int32 m = p.Add(.() { mKind = .Match });
		p.Join(ends, m);
		p.mStart = start == -1 ? m : start;
		return p;
	}

	int32 Add(Node n) { mNodes.Add(n); return (.)mNodes.Count - 1; }

	// An end is a node, and its second way out where it is written as less than 0.
	void Join(List<int32> ends, int32 to)
	{
		for (let e in ends)
			if (e >= 0) mNodes[e].mNext = to; else mNodes[-e - 1].mOther = to;
		ends.Clear();
	}

	int32 Alternatives(List<int32> ends)
	{
		int32 first = Sequence(ends);
		while (mAt < mText.Length && mText[mAt] == '|')
		{
			mAt++;
			List<int32> more = scope .();
			int32 second = Sequence(more);
			first = Add(.() { mKind = .Split, mNext = first, mOther = second });
			ends.AddRange(more);
		}
		return first;
	}

	int32 Sequence(List<int32> ends)
	{
		int32 start = -1;
		while (mAt < mText.Length && mText[mAt] != '|' && mText[mAt] != ')')
		{
			List<int32> outs = scope .();
			int32 one = Repeated(outs);
			if (one == -1) return start;
			if (start == -1) start = one; else Join(ends, one);
			ends.Clear();
			ends.AddRange(outs);
		}
		return start;
	}

	int32 Repeated(List<int32> outs)
	{
		int32 one = One(outs);
		while (one != -1 && mAt < mText.Length)
		{
			switch (mText[mAt])
			{
			case '*':
				int32 s = Add(.() { mKind = .Split, mNext = one });
				Join(outs, s);
				outs.Add(-s - 1);
				one = s;
			case '+':
				int32 s = Add(.() { mKind = .Split, mNext = one });
				Join(outs, s);
				outs.Add(-s - 1);
			case '?':
				int32 s = Add(.() { mKind = .Split, mNext = one });
				outs.Add(-s - 1);
				one = s;
			default:
				return one;
			}
			mAt++;
		}
		return one;
	}

	int32 One(List<int32> outs)
	{
		char8 c = mText[mAt];
		Node n = .();
		switch (c)
		{
		case '(':
			int at = mAt++;
			int32 r = Alternatives(outs);
			if (mAt >= mText.Length || mText[mAt] != ')') { mState = .Err(.Open(at)); return -1; }
			mAt++;
			return r;
		case '*', '+', '?':
			mState = .Err(.Nothing(c, mAt));
			return -1;
		case '.': n.mKind = .Any;
		case '^': n.mKind = .Start;
		case '$': n.mKind = .End;
		case '[':
			int at = mAt++;
			n.mKind = .Set;
			if (mAt < mText.Length && mText[mAt] == '^') { n.mNot = true; mAt++; }
			while (mAt < mText.Length && mText[mAt] != ']')
			{
				char8 lo = mText[mAt], hi = lo;
				if (mAt + 2 < mText.Length && mText[mAt + 1] == '-' && mText[mAt + 2] != ']') { hi = mText[mAt + 2]; mAt += 2; }
				mAt++;
				if (n.mRangeCount == n.mRanges.Count) { mState = .Err(.BadSet(at)); return -1; }
				n.mRanges[n.mRangeCount++] = (lo, hi);
			}
			if (mAt >= mText.Length) { mState = .Err(.BadSet(at)); return -1; }
		case '\\':
			if (++mAt >= mText.Length) { mState = .Err(.Nothing(c, mAt - 1)); return -1; }
			n.mChar = mText[mAt];
		default: n.mChar = c;
		}
		mAt++;
		int32 i = Add(n);
		outs.Add(i);
		return i;
	}

	void Reach(List<int32> set, int32 n, int at, int length)
	{
		if (n < 0 || set.Contains(n)) return;
		switch (mNodes[n].mKind)
		{
		case .Split:
			set.Add(n);
			Reach(set, mNodes[n].mNext, at, length);
			Reach(set, mNodes[n].mOther, at, length);
		case .Start: if (at == 0) Reach(set, mNodes[n].mNext, at, length);
		case .End: if (at == length) Reach(set, mNodes[n].mNext, at, length);
		default: set.Add(n);
		}
	}

	public StringView? Find(StringView s)
	{
		List<int32> now = scope .(), next = scope .();
		for (int from in 0...s.Length)
		{
			int end = -1;
			now.Clear();
			Reach(now, mStart, from, s.Length);
			for (int at = from; now.Count > 0; at++)
			{
				for (let n in now) if (mNodes[n].mKind == .Match) end = at;
				if (at == s.Length) break;
				next.Clear();
				for (let n in now) if (mNodes[n].Takes(s[at])) Reach(next, mNodes[n].mNext, at + 1, s.Length);
				Swap!(now, next);
			}
			if (end >= 0) return s[from..<end];
		}
		return null;
	}
}

class Program
{
	static bool Is(StringView pattern, StringView text, StringView? want)
	{
		String got = scope .();
		switch (Pattern.Compile(pattern))
		{
		case .Err(let e): got.AppendF("{}", e);
		case .Ok(let p):
			if (let v = p.Find(text)) got.Append(v); else got.Append("-");
			delete p;
		}
		if (got == (want ?? "-")) return true;
		Console.WriteLine("{} in {}: {}", pattern, text, got);
		return false;
	}

	public static int32 Main()
	{
		int bad = 0;
		if (!Is("a+b", "xxaaab", "aaab")) bad++;
		if (!Is("(cat|dog)s?", "hotdogs", "dogs")) bad++;
		if (!Is("[a-c0-9]+", "xyzb2c4d", "b2c4")) bad++;
		if (!Is("^b", "ab", null)) bad++;
		if (!Is("[^a]*$", "banana!x", "!x")) bad++;
		if (!Is("a.c\\.", "abc axc.", "axc.")) bad++;
		if (!Is("(a*)*b", "aaaaaaaaaaaaaaaaaaaaaaaac", null)) bad++;
		if (!Is("", "q", "")) bad++;
		if (!Is("a|*", "q", "Nothing(*, 2)")) bad++;
		if (!Is("(a", "q", "Open(0)")) bad++;
		if (!Is("x[ab", "q", "BadSet(1)")) bad++;
		return bad == 0 ? 42 : (.)bad;
	}
}
