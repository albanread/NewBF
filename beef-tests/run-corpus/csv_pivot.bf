// expect: 42
// N41: comma separated text with quotes, summed into a pivot table with sorted headings.
using System;
using System.Collections;

class CsvRow
{
	public append List<String> mFields ~ ClearAndDeleteItems!(_);
	public StringView this[int i] => i < mFields.Count ? mFields[i] : default;
}

class CsvReader
{
	StringView mText;
	int mAt;
	public int Line { get; private set; } = 1;
	public this(StringView text) { mText = text; }

	public bool Next(CsvRow row)
	{
		ClearAndDeleteItems!(row.mFields);
		if (mAt >= mText.Length) return false;
		String field = scope .();
		bool quoted = false;
		Loop: while (true)
		{
			char8 c = mAt < mText.Length ? mText[mAt++] : '\n';
			switch (c)
			{
			case '"' when quoted && mAt < mText.Length && mText[mAt] == '"':
				field.Append('"');
				mAt++;
			case '"':
				quoted = !quoted;
			case ',' when !quoted:
				row.mFields.Add(new .(field));
				field.Clear();
			case '\n' when !quoted || mAt >= mText.Length:
				row.mFields.Add(new String()..Append(field));
				break Loop;
			case '\r':
				continue;
			default:
				field.Append(c);
			}
		}
		Line++;
		return true;
	}
}

class Pivot
{
	struct Cell : this(String row, String col), IHashable
	{
		public int GetHashCode() => row.GetHashCode() * 31 + col.GetHashCode();
	}
	Dictionary<Cell, double> mSums = new .() ~ delete _;
	List<String> mRows = new .() ~ DeleteContainerAndItems!(_);
	List<String> mCols = new .() ~ DeleteContainerAndItems!(_);

	static String Intern(List<String> from, StringView name)
	{
		int at = from.BinarySearchAlt(name, scope (a, b) => StringView(a).CompareTo(b));
		if (at < 0)
		{
			at = ~at;
			from.Insert(at, new .(name));
		}
		return from[at];
	}

	public void Add(StringView row, StringView col, double v)
	{
		let key = Cell(Intern(mRows, row), Intern(mCols, col));
		mSums.TryGetValue(key, var was);
		mSums[key] = was + v;
	}

	public override void ToString(String o)
	{
		for (let c in mCols) o.AppendF(",{}", c);
		for (let r in mRows)
		{
			o.AppendF(";{}", r);
			for (let c in mCols)
				if (mSums.TryGetValue(.(r, c), let v)) o.AppendF(",{0:0.0}", v); else o.Append(",");
		}
	}
}

class Program
{
	public static int32 Main()
	{
		int bad = 0;
		CsvReader r = scope .("shop,item,sum\r\nNorth,\"tea, green\",2.5\nSouth,milk,1\nNorth,milk,3\n\"He said \"\"hi\"\"\",milk,x\nNorth,milk,0.25\n");
		CsvRow row = scope .();
		Pivot p = scope .();
		r.Next(row);
		if (row.mFields.Count != 3 || row[1] != "item" || !row[7].IsEmpty) bad++;
		int wrong = 0;
		while (r.Next(row))
		{
			if (double.Parse(row[2]) case .Ok(let v)) p.Add(row[0], row[1], v);
			else { wrong++; if (row[0] != "He said \"hi\"" || r.Line != 6) bad++; }
		}
		String o = scope .();
		p.ToString(o);
		if (wrong != 1 || o != ",milk,tea, green;North,3.3,2.5;South,1.0,") { Console.WriteLine(o); bad++; }
		return bad == 0 ? 42 : (.)bad;
	}
}
