// expect: 42
// N42: System.Linq, upstream's BeefLinq.
using System;
using System.Collections;
using System.Linq;

class Person
{
    public String mName;
    public int mAge;
    public String mTown;
    public this(String name, int age, String town) { mName = name; mAge = age; mTown = town; }
}

class Program
{
    static void Show<T>(Span<T> s)
    {
        for (let x in s)
            Seen.Add(scope $"{x} ");
        Seen.Line();
    }

    static int Main()
    {
        let l = scope List<int>() { 5, 3, 8, 1, 9, 2, 8 };
        int limit = 4;
        Seen.Line(scope $"{l.Sum()} {l.Min()} {l.Max()} {l.Average()} {l.Count()} {l.First()} {l.Last()}");
        Seen.Line(scope $"{l.Any((x) => x > 8)} {l.All((x) => x > 1)} {l.Contains(9)} {l.Any()}");
        Show<int>(l.Where((x) => x > limit).ToList(.. scope .()));
        Show<float>(l.Select((x) => x * 0.5f).ToList(.. scope .()));
        Show<int>(l.Where((x) => x % 2 == 0).Select((x) => x * x).Skip(1).ToList(.. scope .()));
        Show<int>(l.TakeWhile((x) => x != 1).ToList(.. scope .()));
        Show<int>(l.SkipWhile((x) => x != 1).Take(2).ToList(.. scope .()));
        Show<int>(l.Distinct().ToList(.. scope .()));
        Show<int>(l.OrderBy((x) => x).ToList(.. scope .()));
        Show<int>(l.OrderByDescending((x) => x).ToList(.. scope .()));
        Show<int>(l.Reverse().ToList(.. scope .()));
        Show<int>(l.Concat(scope int[](70, 80)).ToList(.. scope .()));
        Show<int>(l.Union(scope int[](8, 80)).ToList(.. scope .()));
        Show<int>(l.Except(scope int[](8, 9)).ToList(.. scope .()));
        Show<int>(l.Intersect(scope int[](8, 9, 10)).ToList(.. scope .()));
        Show<int>(l.Zip(scope int[](1, 2, 3), (x, y) => x * y).ToList(.. scope .()));
        Show<float>(l.Map(0f, 1f).ToList(.. scope .()));
        Seen.Line(l.Aggregate(100, (sum, x) => sum + x));

        let people = scope List<Person>()
            {
                scope .("Ann", 31, "York"), scope .("Bob", 25, "Hull"), scope .("Cy", 31, "Hull"), scope .("Di", 19, "York")
            };
        for (let p in people.OrderBy((p) => p.mAge))
            Seen.Add(scope $"{p.mName} ");
        Seen.Line();
        for (let g in people.GroupBy((p) => p.mAge))
        {
            Seen.Add(scope $"{g.Key}:");
            for (let p in g)
                Seen.Add(scope $" {p.mName}");
            Seen.Add("; ");
        }
        Seen.Line();
        let ages = scope Dictionary<String, int>();
        people.ToDictionary((p) => p.mName, (p) => p.mAge, ages);
        Seen.Line(scope $"{ages["Cy"]} {ages.Count} {people.Select((p) => p.mAge).Sum()}");
        let lists = scope List<List<int>>() { l, scope .() { 100 } };
        Show<int>(lists.SelectMany((x) => x).ToList(.. scope .()));

        int[] a = scope .(3, 1, 2);
        Seen.Line(scope $"{a.Sum()} {a.Where((x) => x > 1).Count()} {a.SequenceEquals(scope int[](3, 1, 2))}");
        for (let x in Enumerable.Range(3, 6))
            Seen.Add(scope $"{x} ");
        for (let x in Enumerable.Repeat("ha", 2))
            Seen.Add(scope $"{x} ");
        Seen.Line();
        return Seen.Done(
            "36 1 9 5 7 5 8\n" +
            "True False True True\n" +
            "5 8 9 8 \n" +
            "2.5 1.5 4 0.5 4.5 1 4 \n" +
            "4 64 \n" +
            "5 3 8 \n" +
            "1 9 \n" +
            "5 3 8 1 9 2 \n" +
            "1 2 3 5 8 8 9 \n" +
            "9 8 8 5 3 2 1 \n" +
            "8 2 9 1 8 3 5 \n" +
            "5 3 8 1 9 2 8 70 80 \n" +
            "5 3 8 1 9 2 80 \n" +
            "5 3 1 2 \n" +
            "8 9 \n" +
            "5 6 24 \n" +
            "0.5 0.25 0.875 0 1 0.125 0.875 \n" +
            "136\n" +
            "Di Bob Ann Cy \n" +
            "31: Ann Cy; 25: Bob; 19: Di; \n" +
            "31 4 106\n" +
            "5 3 8 1 9 2 8 100 \n" +
            "6 2 True\n" +
            "3 4 5 ha ha \n");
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
