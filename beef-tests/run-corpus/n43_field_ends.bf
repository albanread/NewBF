// expect: 42
// N43: what a field's destructor does is checked as any statement is, and knows
// what `_` is; the second name of a declaration has one of its own; an array
// that is an element or a loop's variable is given to a mixin.
using System;
using System.Collections;

class Log
{
	public static String sText = new .() ~ delete _;
	public static void Add(Object o) { sText.AppendF("{} ", o); }
}

class Rows
{
	public List<String[]> mRows = new .() ~ { for (let r in _) DeleteContainerAndItems!(r); delete _; };
	public Dictionary<int, String[]> mById = new .() ~ { for (let r in _.Values) DeleteContainerAndItems!(r); delete _; };
	public int mN = 3 ~ Log.Add(_);
	public String mA, mB = new .("b") ~ { Log.Add(_); delete _; };
	public String P { get; set; } ~ delete _;
	public delegate void() mDone ~ { if (_ != null) _(); delete _; };
}

class Holder { public String[] mAll; }

class Program
{
	static mixin First(var a) { a[0] }

	static int Main()
	{
		{
			let r = scope Rows();
			r.mRows.Add(new .(new .("x"), new .("y")));
			r.mById[4] = new .(new .("z"));
			r.P = new .("p");
			r.mDone = new () => Log.Add("done");
			Log.Add(First!(r.mRows[0]));
			for (let row in r.mRows) Log.Add(First!(row));
		}
		let h = scope Holder();
		h.mAll = new .(new .("q"));
		ClearAndDeleteAll(h);
		Console.WriteLine(Log.sText);
		return Log.sText == "x x done b 3 True " ? 42 : 1;
	}

	static void ClearAndDeleteAll(Holder h)
	{
		for (let s in h.mAll) delete s;
		DeleteAndNullify!(h.mAll);
		Log.Add(h.mAll == null);
	}
}
