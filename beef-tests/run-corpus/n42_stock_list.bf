// expect: 42
// N42: a stock list asked with System.Linq and DateTime.
using System;
using System.Collections;
using System.Linq;

namespace Stock;

enum Kind { Tool, Paint, Timber }

class Item
{
    public String mName ~ delete _;
    public Kind mKind;
    public int mCount;
    public float mPrice;
    public DateTime mBought;

    public this(StringView name, Kind kind, int count, float price, DateTime bought)
    {
        mName = new .(name);
        mKind = kind;
        mCount = count;
        mPrice = price;
        mBought = bought;
    }

    public float Value => mCount * mPrice;
}

class Program
{
    static List<Item> sItems = new .() ~ DeleteContainerAndItems!(_);

    static void Show(StringView title, List<StringView> names)
    {
        Seen.Add(scope $"{title}:");
        for (let n in names)
            Seen.Add(scope $" {n}");
        Seen.Line();
    }

    static int Main()
    {
        let day = DateTime(2026, 1, 31);
        sItems.Add(new .("hammer", .Tool, 4, 12.5f, day));
        sItems.Add(new .("saw", .Tool, 2, 18, day.AddMonths(1)));
        sItems.Add(new .("white", .Paint, 30, 6.25f, day.AddDays(-40)));
        sItems.Add(new .("oak", .Timber, 7, 41, day.AddYears(-1)));
        sItems.Add(new .("pine", .Timber, 25, 9.5f, day.AddMonths(2)));
        sItems.Add(new .("green", .Paint, 0, 7.5f, day));

        Show("many", sItems.Where((i) => i.mCount > 5).Select((i) => StringView(i.mName)).ToList(.. scope .()));
        Show("by value", sItems.Where((i) => i.mCount > 0).OrderByDescending((i) => i.Value).Select((i) => StringView(i.mName)).ToList(.. scope .()));
        Seen.Line(scope $"{sItems.Select((i) => i.mCount).Sum()} things, {sItems.Any((i) => i.mCount == 0)}, {sItems.All((i) => i.mPrice > 5)}");
        let dear = sItems.Select((i) => i.mPrice).Max();
        Seen.Line(scope $"the dearest is {dear:0.00}");

        let totals = scope Dictionary<Kind, (int count, float value)>();
        for (let item in sItems)
        {
            totals.TryAdd(item.mKind, ?, let total);
            total.count += item.mCount;
            total.value += item.Value;
        }
        for (let kind in Enum.GetValues<Kind>())
        {
            let total = totals[kind];
            Seen.Line(scope $"{kind,-7}{total.count,4}{total.value,10:0.00}");
        }

        int old = 0;
        for (let item in sItems)
        {
            let age = day - item.mBought;
            if (age.Days > 30)
            {
                old++;
                Seen.Line(scope $"{item.mName} bought {item.mBought:d MMM yyyy}, {age.Days} days before");
            }
            else if (item.mBought > day)
                Seen.Line(scope $"{item.mName} comes on {item.mBought:dddd d MMMM}");
        }
        Seen.Line(scope $"{old} old");
        return Seen.Done(
            "many: white oak pine\n" +
            "by value: oak pine white hammer saw\n" +
            "68 things, True, True\n" +
            "the dearest is 41.00\n" +
            "Tool      6     86.00\n" +
            "Paint    30    187.50\n" +
            "Timber   32    524.50\n" +
            "saw comes on Saturday 28 February\n" +
            "white bought 22 Dec 2025, 40 days before\n" +
            "oak bought 31 Jan 2025, 365 days before\n" +
            "pine comes on Tuesday 31 March\n" +
            "2 old\n");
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
