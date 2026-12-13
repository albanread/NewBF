// expect: 42
// N41: a small table store: rows of variants, an index kept by events, queries made of delegates.
using System;
using System.Collections;

struct Cell : IHashable
{
	enum Kind { Nothing, Number, Word }
	Kind mKind;
	int64 mNumber;
	String mWord;

	public static implicit operator Cell(int v) { Cell c = default; c.mKind = .Number; c.mNumber = v; return c; }
	public static implicit operator Cell(String s) { Cell c = default; c.mKind = .Word; c.mWord = s; return c; }
	public static bool operator==(Cell a, Cell b)
	{
		if (a.mKind != b.mKind) return false;
		return a.mKind == .Word ? a.mWord == b.mWord : a.mNumber == b.mNumber;
	}
	public static int operator<=>(Cell a, Cell b)
	{
		if (a.mKind != b.mKind) return a.mKind <=> b.mKind;
		return a.mKind == .Word ? String.Compare(a.mWord, b.mWord, false) : a.mNumber <=> b.mNumber;
	}
	public int GetHashCode() { return mKind == .Word ? mWord.GetHashCode() : (int)mNumber; }
	public override void ToString(String s) { if (mKind == .Word) s.Append(mWord); else if (mKind == .Number) s.AppendF("{}", mNumber); else s.Append("-"); }
}

class Row
{
	public Cell[] mCells ~ delete _;
	public int mId;
	public this(int id, params Cell[] cells)
	{
		mId = id;
		mCells = new Cell[cells.Count];
		for (int i < cells.Count) mCells[i] = cells[i];
	}
}

class Table
{
	append List<String> mColumns;
	append List<Row> mRows ~ ClearAndDeleteItems!(_);
	public Event<delegate void(Row row, bool added)> mChanged ~ _.Dispose();
	int mNext = 1;

	public this(params String[] columns) { for (let c in columns) mColumns.Add(c); }

	public int Column(StringView name) { return mColumns.FindIndex(scope (c) => name == c); }

	public Row Insert(params Cell[] cells)
	{
		Runtime.Assert(cells.Count == mColumns.Count);
		Row r = new Row(mNext++, params cells);
		mRows.Add(r);
		mChanged(r, true);
		return r;
	}

	public int Delete(delegate bool(Row) which)
	{
		int n = 0;
		for (int i = mRows.Count - 1; i >= 0; i--)
		{
			if (!which(mRows[i])) continue;
			Row r = mRows[i];
			mRows.RemoveAt(i);
			mChanged(r, false);
			delete r;
			n++;
		}
		return n;
	}

	public void Select(List<Row> into, delegate bool(Row) which = null, int orderBy = -1, bool down = false)
	{
		for (let r in mRows)
			if (which == null || which(r)) into.Add(r);
		if (orderBy >= 0)
			into.Sort(scope (a, b) => { int c = a.mCells[orderBy] <=> b.mCells[orderBy]; return down ? -c : c; });
	}
}

class Index
{
	append Dictionary<Cell, List<Row>> mRows;
	int mColumn;
	public ~this() { for (let l in mRows.Values) delete l; }
	public this(Table t, StringView column)
	{
		mColumn = t.Column(column);
		t.mChanged.Add(new => Changed);
	}
	void Changed(Row row, bool added)
	{
		if (mRows.TryAdd(row.mCells[mColumn], let key, let list)) *list = new List<Row>();
		if (added) (*list).Add(row); else (*list).Remove(row);
	}
	public int Count(Cell c) { return mRows.TryGetValue(c, let l) ? l.Count : 0; }
}

class Program
{
	static void Show(List<Row> rows, int column, String o)
	{
		o.Clear();
		for (let r in rows) o.AppendF("{}{}", @r.Index == 0 ? "" : " ", r.mCells[column]);
	}

	public static int32 Main()
	{
		int bad = 0;
		Table t = scope .("name", "town", "age");
		Index towns = scope .(t, "town");
		t.Insert("Ann", "Ely", 31);
		t.Insert("Bob", "Bath", 27);
		t.Insert("Cid", "Ely", 64);
		t.Insert("Dee", "York", 19);
		t.Insert("Eve", "Ely", 45);
		int age = t.Column("age"), name = t.Column("name");
		if (age != 2 || t.Column("none") != -1) bad++;
		if (towns.Count("Ely") != 3 || towns.Count("Rome") != 0) bad++;
		String o = scope .();
		List<Row> got = scope .();
		t.Select(got, null, age);
		Show(got, name, o);
		if (o != "Dee Bob Ann Eve Cid") { Console.WriteLine(o); bad++; }
		got.Clear();
		t.Select(got, scope (r) => r.mCells[age] > 30, name, true);
		Show(got, name, o);
		if (o != "Eve Cid Ann") { Console.WriteLine(o); bad++; }
		if (t.Delete(scope (r) => r.mCells[1] == "Ely" && r.mCells[age] < 50) != 2 || towns.Count("Ely") != 1) bad++;
		got.Clear();
		t.Select(got);
		Show(got, age, o);
		if (o != "27 64 19") { Console.WriteLine(o); bad++; }
		return bad == 0 ? 42 : (.)bad;
	}
}
