// expect: 42
// N42: a log read, counted and reported, by the hour.
using System;
using System.Collections;
using System.Linq;

namespace LogReport;

enum Level { Debug, Info, Warning, Error }

class Entry
{
    public DateTime mWhen;
    public Level mLevel;
    public String mSource = new .() ~ delete _;
    public String mText = new .() ~ delete _;

    public static Result<Entry> Parse(StringView line)
    {
        var parts = line.Split(' ', 5);
        StringView date = Try!(parts.GetNext());
        StringView time = Try!(parts.GetNext());
        let level = Try!(Enum.Parse<Level>(Try!(parts.GetNext()), true));
        StringView source = Try!(parts.GetNext());
        StringView text = Try!(parts.GetNext());
        if (!source.StartsWith('[') || !source.EndsWith(']'))
            return .Err;
        source = source[1...^2];

        int[6] n = ?;
        int at = 0;
        for (let part in date.Split('-'))
            n[at++] = Try!(int.Parse(part));
        for (let part in time.Split(':'))
            n[at++] = Try!(int.Parse(part));
        if (at != 6)
            return .Err;

        let entry = new Entry();
        entry.mWhen = .(n[0], n[1], n[2], n[3], n[4], n[5]);
        entry.mLevel = level;
        entry.mSource.Set(source);
        entry.mText.Set(text);
        return entry;
    }
}

class Program
{
    const String cLog = """
        2024-02-28 23:59:30 info [disk] volume mounted
        2024-02-28 23:59:58 warning [net] slow answer from 10.0.0.1
        2024-02-29 00:00:05 error [net] lost connection
        nonsense
        2024-02-29 00:01:10 debug [disk] 12 blocks cached
        2024-02-29 00:02:00 Error [disk] bad block 771
        2024-02-29 00:02:40 loud [disk] what
        2024-02-29 00:10:15 info [net] connected again
        """;

    static int Main()
    {
        List<Entry> entries = scope .();
        defer ClearAndDeleteItems!(entries);
        int bad = 0;
        for (let line in cLog.Split('\n'))
        {
            switch (Entry.Parse(line))
            {
            case .Ok(let e): entries.Add(e);
            case .Err: bad++;
            }
        }
        Seen.Line(scope $"{entries.Count} entries, {bad} bad lines");

        for (let level in Enum.GetValues<Level>())
            Seen.Line(scope $"{level,-8}|{entries.Where(scope (e) => e.mLevel == level).Count(),3}");

        Dictionary<StringView, List<Entry>> bySource = scope .();
        for (let e in entries)
        {
            if (!bySource.TryAdd(e.mSource, ?, var list))
                (*list).Add(e);
            else
                *list = scope:: .() { e };
        }
        let names = scope List<StringView>(bySource.Keys);
        names.Sort();
        for (let name in names)
        {
            let list = bySource[name];
            let span = list.Back.mWhen - list.Front.mWhen;
            Seen.Line(scope $"{name}: {list.Count} in {span.TotalMinutes:0.00} min");
        }

        let errors = scope String();
        for (let e in entries.Where(scope (e) => e.mLevel >= .Warning))
        {
            if (!errors.IsEmpty)
                errors.Append("; ");
            e.mWhen.ToString(errors, "HH:mm");
            errors.AppendF($" {e.mText}");
        }
        Seen.Line(errors);
        return Seen.Done(
            "6 entries, 2 bad lines\n" +
            "Debug   |  1\n" +
            "Info    |  2\n" +
            "Warning |  1\n" +
            "Error   |  2\n" +
            "disk: 3 in 2.50 min\n" +
            "net: 3 in 10.28 min\n" +
            "23:59 slow answer from 10.0.0.1; 00:00 lost connection; 00:02 bad block 771\n");
    }
}

/// Keeps the lines written, and at the end compares them with what they should be.
static class Seen {
    static String sText = new String() ~ delete _;
    public static void Line(StringView s) { sText.Append(s); sText.Append('\n'); }
    public static void Line() { sText.Append('\n'); }
    public static void Add(StringView s) { sText.Append(s); }
    public static void Line(int n) { sText.AppendF("{}\n", n); }
    public static int Done(StringView want) {
        if (sText == want) return 42;
        Console.WriteLine("got:");
        Console.WriteLine(sText);
        return 1;
    }
}
