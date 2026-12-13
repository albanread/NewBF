// expect: 42
// N42: shortest ways through a map, and tasks put in order.
using System;
using System.Collections;
using System.Diagnostics;

namespace Routes;

typealias Edge = (int to, int cost);

class Graph
{
    append List<String> mNames;
    append List<List<Edge>> mEdges;
    append Dictionary<StringView, int> mIndex;
    append Dictionary<int, int> mTolls;

    public ~this()
    {
        ClearAndDeleteItems!(mNames);
        ClearAndDeleteItems!(mEdges);
    }

    public int Place(StringView name)
    {
        if (mIndex.TryGetValue(name, let at))
            return at;
        let own = new String(name);
        mNames.Add(own);
        mEdges.Add(new .());
        mIndex[own] = mNames.Count - 1;
        return mNames.Count - 1;
    }

    public void Road(StringView from, StringView to, int cost, bool oneWay = false)
    {
        let a = Place(from), b = Place(to);
        mEdges[a].Add((b, cost));
        if (!oneWay)
            mEdges[b].Add((a, cost));
    }

    public void Toll(StringView from, StringView to, int cost) => mTolls[Place(from) * 1000 + Place(to)] = cost;

    public Result<int> Shortest(StringView from, StringView to, List<StringView> by)
    {
        let start = Place(from), end = Place(to);
        let count = mNames.Count;
        int[] best = scope .[count];
        int[] before = scope .[count];
        bool[] done = scope .[count];
        best.SetAll(int.MaxValue);
        before.SetAll(-1);
        best[start] = 0;
        repeat
        {
            int at = -1;
            for (let i < count)
                if (!done[i] && best[i] != int.MaxValue && (at < 0 || best[i] < best[at]))
                    at = i;
            if (at < 0)
                return .Err;
            if (at == end)
                break;
            done[at] = true;
            for (let (next, cost) in mEdges[at])
            {
                mTolls.TryGetValue(at * 1000 + next, let toll);
                let sum = best[at] + cost + toll;
                if (sum < best[next])
                {
                    best[next] = sum;
                    before[next] = at;
                }
            }
        }
        while (true);
        for (int at = end; at >= 0; at = before[at])
            by.Insert(0, mNames[at]);
        return best[end];
    }

    /// The places in an order in which every one-way road goes forward.
    public bool InOrder(List<StringView> to)
    {
        let into = scope Dictionary<int, int>();
        for (let edges in mEdges)
            for (let e in edges)
                into[e.to] = into.GetValueOrDefault(e.to) + 1;
        let ready = scope Queue<int>();
        for (let i < mNames.Count)
            if (!into.ContainsKey(i))
                ready.Add(i);
        while (ready.Count > 0)
        {
            let at = ready.PopFront();
            to.Add(mNames[at]);
            for (let e in mEdges[at])
                if (--into[e.to] == 0)
                    ready.Add(e.to);
        }
        return to.Count == mNames.Count;
    }
}

static
{
    public static int GetValueOrDefault<K, V>(this Dictionary<K, V> d, K key) where K : IHashable where V : int
    {
        if (d.TryGetValue(key, let v))
            return v;
        return 0;
    }
}

class Program
{
    static void Joined(List<StringView> names, StringView between, String to) => to.Join(between, names.GetEnumerator());

    static int Main()
    {
        let map = scope Graph();
        map.Road("Ely", "March", 14);
        map.Road("Ely", "Soham", 6);
        map.Road("Soham", "Newmarket", 8);
        map.Road("Ely", "Newmarket", 13);
        map.Road("March", "Wisbech", 10);
        map.Road("Newmarket", "Bury", 14);
        map.Place("Skye");
        map.Toll("Ely", "Newmarket", 5);
        for (let (a, b) in (StringView, StringView)[?](("Ely", "Newmarket"), ("Newmarket", "Ely"), ("Wisbech", "Bury"), ("Ely", "Skye")))
        {
            let by = scope List<StringView>();
            switch (map.Shortest(a, b, by))
            {
            case .Ok(let cost):
                Seen.Line(scope $"{cost,3}: {Joined(by, " - ", .. scope .())}");
            case .Err:
                Seen.Line(scope $"no way from {a} to {b}");
            }
        }

        let tasks = scope Graph();
        tasks.Road("paint", "hang", 1, true);
        tasks.Road("saw", "glue", 1, true);
        tasks.Road("glue", "paint", 1, true);
        tasks.Road("measure", "saw", 1, true);
        tasks.Road("measure", "hang", 1, true);
        let order = scope List<StringView>();
        Seen.Line(scope $"{tasks.InOrder(order)} {Joined(order, ", ", .. scope .())}");
        tasks.Road("hang", "measure", 1, true);
        Seen.Line(scope $"{tasks.InOrder(order..Clear())} {order.Count}");
        return Seen.Done(
            " 14: Ely - Soham - Newmarket\n" +
            " 13: Newmarket - Ely\n" +
            " 52: Wisbech - March - Ely - Soham - Newmarket - Bury\n" +
            "no way from Ely to Skye\n" +
            "True measure, saw, glue, paint, hang\n" +
            "False 0\n");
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
