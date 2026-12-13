// expect: 42
// N41: an edit buffer with a gap, commands with undo and redo as objects, marks that move, and find and replace.
using System;
using System.Collections;

class GapBuffer
{
	char8[] mData = new char8[8] ~ delete _;
	int mGap, mGapEnd = 8;
	public int Length => mData.Count - (mGapEnd - mGap);
	public char8 this[int i] => mData[i < mGap ? i : i + mGapEnd - mGap];

	void MoveTo(int at)
	{
		while (mGap > at) mData[--mGapEnd] = mData[--mGap];
		while (mGap < at) mData[mGap++] = mData[mGapEnd++];
	}
	public void Insert(int at, StringView s)
	{
		MoveTo(at);
		if (mGapEnd - mGap < s.Length)
		{
			int size = (mData.Count + s.Length) * 2;
			char8[] more = new char8[size];
			int tail = mData.Count - mGapEnd;
			mData.CopyTo(more, 0, 0, mGap);
			mData.CopyTo(more, mGapEnd, size - tail, tail);
			delete mData;
			mData = more;
			mGapEnd = size - tail;
		}
		for (let c in s.RawChars) mData[mGap++] = c;
	}
	public void Remove(int at, int count) { MoveTo(at); mGapEnd += count; }
	public override void ToString(String o) { for (int i < Length) o.Append(this[i]); }
}

class Editor
{
	abstract class Command
	{
		public abstract void Do(Editor e);
		public abstract void Undo(Editor e);
		public virtual bool Join(Command next) => false;
	}

	class Insert : Command
	{
		public int mAt;
		public String mText = new .() ~ delete _;
		public override void Do(Editor e) { e.Put(mAt, mText); }
		public override void Undo(Editor e) { e.Take(mAt, mText.Length); }
		public override bool Join(Command next)
		{
			if (let i = next as Insert)
				if (i.mAt == mAt + mText.Length && i.mText != " ")
				{
					mText.Append(i.mText);
					return true;
				}
			return false;
		}
	}

	class Remove : Command
	{
		public int mAt, mCount;
		String mWas ~ delete _;
		public override void Do(Editor e)
		{
			mWas = mWas ?? new .();
			mWas.Clear();
			for (int i in mAt..<(mAt + mCount)) mWas.Append(e.mText[i]);
			e.Take(mAt, mCount);
		}
		public override void Undo(Editor e) { e.Put(mAt, mWas); }
	}

	public GapBuffer mText = new .() ~ delete _;
	List<Command> mDone = new .() ~ DeleteContainerAndItems!(_);
	List<Command> mUndone = new .() ~ DeleteContainerAndItems!(_);
	public Dictionary<char8, int> mMarks = new .() ~ delete _;

	void Put(int at, StringView s)
	{
		mText.Insert(at, s);
		for (var m in ref mMarks.Values) if (m > at) m += s.Length;
	}
	void Take(int at, int count)
	{
		mText.Remove(at, count);
		for (var m in ref mMarks.Values) if (m > at) m = Math.Max(at, m - count);
	}
	void Run(Command c)
	{
		c.Do(this);
		ClearAndDeleteItems!(mUndone);
		if (mDone.Count > 0 && mDone.Back.Join(c)) { delete c; return; }
		mDone.Add(c);
	}
	public void Type(int at, StringView s) { var i = new Insert() { mAt = at }; i.mText.Set(s); Run(i); }
	public void Delete(int at, int count) => Run(new Remove() { mAt = at, mCount = count });
	public bool Undo() => Step(mDone, mUndone, scope (c) => c.Undo(this));
	public bool Redo() => Step(mUndone, mDone, scope (c) => c.Do(this));
	bool Step(List<Command> from, List<Command> to, delegate void(Command) f)
	{
		if (from.IsEmpty) return false;
		Command c = from.PopBack();
		f(c);
		to.Add(c);
		return true;
	}
	public int Replace(StringView what, StringView with)
	{
		int n = 0;
		for (int i = 0; i + what.Length <= mText.Length; i++)
		{
			bool same = true;
			for (int k < what.Length) if (mText[i + k] != what[k]) { same = false; break; }
			if (!same) continue;
			Delete(i, what.Length);
			Type(i, with);
			i += with.Length - 1;
			n++;
		}
		return n;
	}
}

class Program
{
	public static int32 Main()
	{
		int bad = 0;
		Editor e = scope .();
		void Is(StringView want, int line = Compiler.CallerLineNum)
		{
			String s = scope .();
			e.mText.ToString(s);
			if (s == want) return;
			Console.WriteLine("{}: {}", line, s);
			bad++;
		}
		for (let c in "the cat".RawChars) e.Type(@c.Index, .(&c, 1));
		Is("the cat");
		e.mMarks['a'] = 4;
		e.Type(4, "fat ");
		Is("the fat cat");
		if (e.mMarks['a'] != 4) bad++;
		e.mMarks['b'] = 8;
		e.Delete(0, 4);
		Is("fat cat");
		if (e.mMarks['b'] != 4 || e.mMarks['a'] != 0) bad++;
		if (e.Replace("at", "ound") != 2) bad++;
		Is("found cound");
		while (e.Undo()) { }
		Is("");
		e.Redo();
		Is("the");
		e.Redo();
		e.Redo();
		Is("the fat cat");
		e.Type(11, "!");
		if (e.Redo()) bad++;
		Is("the fat cat!");
		return bad == 0 ? 42 : (.)bad;
	}
}
