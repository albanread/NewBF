// expect: 42
// N41: a log reader: lines to records, counted by hour and level, longest gap, with StringView keys, enums with flags, and sorting.
using System;
using System.Collections;

[AllowDuplicates]
enum Level : int32 { Debug = 1, Info = 2, Warn = 4, Error = 8, Bad = Warn | Error, All = Debug | Info | Bad }

struct Record
{
	public int32 mTime;
	public Level mLevel;
	public StringView mWho, mText;
	public int32 Hour => mTime / 3600;

	public static Result<Record> Parse(StringView line)
	{
		Record r = .();
		int part = 0;
		for (var p in line.Split(' ', 4))
		{
			switch (part++)
			{
			case 0:
				int32[3] t = .();
				for (let n in p.Split(':'))
				{
					if (@n.MatchIndex > 2) return .Err;
					t[@n.MatchIndex] = Try!(int32.Parse(n));
				}
				r.mTime = t[0] * 3600 + t[1] * 60 + t[2];
			case 1: r.mLevel = Try!(Enum.Parse<Level>(p, true));
			case 2: r.mWho = p..Trim('[')..Trim(']');
			case 3: r.mText = p;
			}
		}
		return part == 4 ? r : .Err;
	}
}

class Report
{
	public List<Record> mAll = new .() ~ delete _;
	public int mBroken;
	public Level mShow = .All;

	public void Read(StringView text)
	{
		for (let line in text.Split('\n', .RemoveEmptyEntries))
		{
			if (Record.Parse(line) case .Ok(let r)) mAll.Add(r);
			else mBroken++;
		}
	}

	public void Who(String o)
	{
		Dictionary<StringView, (int count, Level worst)> seen = scope .();
		for (let r in mAll)
		{
			if (!mShow.HasFlag(r.mLevel)) continue;
			if (seen.TryAdd(r.mWho, ?, let v)) *v = (0, .Debug);
			v.count++;
			if (r.mLevel > v.worst) v.worst = r.mLevel;
		}
		List<(StringView who, int count, Level worst)> rows = scope .();
		for (let kv in seen) rows.Add((kv.key, kv.value.count, kv.value.worst));
		rows.Sort(scope (a, b) => { int c = b.count <=> a.count; return c != 0 ? c : a.who <=> b.who; });
		for (let (who, count, worst) in rows) o.AppendF("{}:{}:{} ", who, count, worst);
	}

	public int32 LongestGap()
	{
		int32 most = 0;
		for (int i = 1; i < mAll.Count; i++) most = Math.Max(most, mAll[i].mTime - mAll[i - 1].mTime);
		return most;
	}
}

class Program
{
	const String cLog = """
		08:00:01 info [disk] ready
		08:00:09 debug [net] looking for a name
		08:59:59 warn [disk] slow: 12 ms
		nonsense
		09:10:00 error [net] no answer from 10.0.0.1
		09:10:05 info [net] trying again

		9:xx:10 info [net] broken time
		11:00:00 info [ui] hello
		""";

	public static int32 Main()
	{
		int bad = 0;
		Report r = scope .();
		r.Read(cLog);
		if (r.mAll.Count != 6 || r.mBroken != 2) { Console.WriteLine("{} {}", r.mAll.Count, r.mBroken); bad++; }
		String o = scope .();
		r.Who(o);
		if (o != "net:3:Error disk:2:Warn ui:1:Info ") { Console.WriteLine(o); bad++; }
		o.Clear();
		r.mShow = .Bad;
		r.Who(o);
		if (o != "disk:1:Warn net:1:Error ") { Console.WriteLine(o); bad++; }
		if (r.LongestGap() != 6595 || r.mAll[3].Hour != 9 || r.mAll[3].mText != "no answer from 10.0.0.1") { Console.WriteLine(r.LongestGap()); bad++; }
		return bad == 0 ? 42 : (.)bad;
	}
}
