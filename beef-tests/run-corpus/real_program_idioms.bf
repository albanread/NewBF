// expect: 0
// N38: what BeefTools/RandoCode and Beefy2D's StructuredData use: a store
// through `p++`, `let` in a parenthesised operand of `&&`, a case without its
// dot in the enum's own method, `new => Method`, local functions that index a
// captured pointer, `new .[…]` into a place, `ref list.Back`, `_ = e`.
using System;
using System.Collections;

enum ReadError
{
	case End;
	case Format(int line);

	public int Line()
	{
		switch (this)
		{
		case End: return -1;
		case Format(let line): return line;
		}
	}
}

struct Entry { public int32 mLast = 1; public int32 mCount = 2; }

class Watcher
{
	public delegate void() mOnClose ~ delete _;
	public int mClosed;
	public int[] mSizes ~ delete _;
	public List<String>[] mGroups;

	public this()
	{
		mOnClose = new => Close;
		mSizes = new .[](3, 4, 5);
		mGroups = new List<String>[2];
		for (int i < 2) mGroups[i] = new List<String>();
	}

	public ~this()
	{
		for (let g in mGroups) delete g;
		delete mGroups;
	}

	void Close() { mClosed++; }
	public int Twice(int n) => n * 2;
}

class Program
{
	static int Length(Object val, bool ask)
	{
		if ((ask) && (let s = val as String))
			return s.Length;
		return -1;
	}

	static int32 Main(String[] args)
	{
		if (args.Count != 0) return 1;

		char8[5] text = default;
		char8* p = &text;
		*(p++) = 'a'; *p++ = 'b'; *(++p) = 'd'; *(--p) = 'c';
		if (StringView(&text, 4) != "abcd") return 2;

		if (Length(scope String("four"), true) != 4 || Length(scope String("four"), false) != -1) return 3;
		if (ReadError.Format(12).Line() != 12 || ReadError.End.Line() != -1) return 4;

		let w = scope Watcher();
		w.mOnClose(); w.mOnClose();
		if (w.mClosed != 2 || w.mSizes[2] != 5 || w.mGroups[1].Count != 0) return 5;

		char8* chars = &text;
		int at = 0;
		char8 Next() { char8 c = chars[at]; if (c != 0) at++; return c; }
		char8* Here() { return &chars[at]; }
		void Put(char8 c) { chars[at] = c; }
		Next(); Put('X');
		if (Next() != 'X' || *Here() != 'c') return 6;

		let list = scope List<Entry>();
		list.Add(.()); list.Add(.());
		var last = ref list.Back;
		last.mLast = 9;
		list.Front.mCount = 8;
		if (list[1].mLast != 9 || list[0].mCount != 8 || list[0].mLast != 1) return 7;

		_ = w.Twice(2);
		return 0;
	}
}
