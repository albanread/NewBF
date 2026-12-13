// expect: 42
// N42: ranges and ^n as values, and what they take from a list, an array and a
// text; a list given to its own AddRange (it went on for ever); what becomes a
// span is added as one.
using System;
using System.Collections;

class Probe : IEnumerable<int32>
{
    public List<int32> mSeen = new .() { 100, 200 } ~ delete _;
    public List<int32> mSpan = new .() { 1, 2, 3 } ~ delete _;
    public List<int32>.Enumerator GetEnumerator() => mSeen.GetEnumerator();
    public static implicit operator Span<int32>(Probe p) => p.mSpan;
}

class Program
{
    static void Show<T>(Span<T> s)
    {
        for (let x in s)
            Seen.Add(scope $"{x} ");
        Seen.Line();
    }

    static int Sum<T>(T s) where T : IEnumerable<int>
    {
        int n = 0;
        for (let x in s.GetEnumerator())
            n += x;
        return n;
    }

    static int Main()
    {
        // A list given to itself: the block that holds it must last.
        let list = scope List<int32>();
        list.AddRange(scope Probe());
        list.AddRange(list);
        list.AddRange(list);
        list.AddRange(scope int32[](8, 9));
        list.AddRange(.(list.Ptr, 2));
        Show<int32>(list);
        let set = scope HashSet<int32>() { 42 };
        list.Clear();
        list.AddRange(set);
        Show<int32>(list);

        // Ranges as values.
        let half = 1..<4;
        let closed = 1...4;
        let open = 2...;
        let back = 1...^2;
        Seen.Line(scope $"{half} {closed} {open} {back} {half.Length} {closed.Length} {Sum(half)} {Sum(closed)} {Sum(1...10)}");
        let li = scope List<int>();
        li.AddRange(half);
        li.AddRange(7...9);
        Show<int>(li);
        let ranges = scope List<Range>() { 1..<3, half };
        int total = 0;
        for (let r in ranges)
            for (let i in r)
                total = total * 10 + i;
        Seen.Line(total);

        // And what is taken by them.
        int[] a = scope .(1, 2, 3, 4, 5);
        Seen.Line(scope $"{a[half].Length} {a[closed][0]} {a[open][0]} {a[back].Length} {li[half][0]} {li[back].Length}");
        StringView v = "abcdef";
        String s = "ghijkl";
        Seen.Line(scope $"{v[half]} {v[1...3]} {v[2...]} {v[open]} {s[closed]} {s[..<3]} {s[back]} {"mnopqr"[1...^2]}");
        let last = ^1;
        int[3] z = .(6, 7, 8);
        a[last] += 10;
        a[^2] = 40;
        li[last]++;
        Object o = s;
        Seen.Line(scope $"{a[last]} {a[3]} {z[last]} {li[last]} {v[last]} {"xyz"[^2]} {((String)o)[0...1]} {last}");
        return Seen.Done(
            "1 2 3 1 2 3 1 2 3 1 2 3 8 9 1 2 \n" +
            "42 \n" +
            "1..<4 1...4 2...^1 1...^2 3 3 6 10 55\n" +
            "1 2 3 7 8 9 \n" +
            "12123\n" +
            "3 2 3 3 2 4\n" +
            "bcd bcd cdef cdef hijk ghi hijk nopq\n" +
            "15 40 8 10 f y gh ^1\n");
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
