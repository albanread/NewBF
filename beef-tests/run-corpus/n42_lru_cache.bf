// expect: 42
// N42: a cache that forgets what was used least lately.
using System;
using System.Collections;

namespace LruCache;

/// Keeps the entries used last, up to a total cost.
class Cache<TKey, TValue> where TKey : IHashable
{
    class Node
    {
        public TKey mKey;
        public TValue mValue;
        public int mCost;
        public Node mPrev;
        public Node mNext;
    }

    public struct Stats
    {
        public int mHits;
        public int mMisses;
        public int mDropped;

        public float HitRate => (mHits + mMisses == 0) ? 0 : (float)mHits / (mHits + mMisses);

        public override void ToString(String str)
        {
            str.AppendF($"{mHits} hits, {mMisses} misses, {mDropped} dropped ({HitRate * 100:0.0}%)");
        }
    }

    readonly int mLimit;
    int mCost;
    Node mHead;
    Node mTail;
    Dictionary<TKey, Node> mNodes = new .() ~ DeleteDictionaryAndValues!(_);
    public Stats mStats;
    public delegate void(TKey key, TValue value) OnDrop ~ delete _;

    public int Count => mNodes.Count;
    public int Cost => mCost;

    public this(int limit)
    {
        mLimit = limit;
    }

    void Unlink(Node n)
    {
        if (n.mPrev != null)
            n.mPrev.mNext = n.mNext;
        else
            mHead = n.mNext;
        if (n.mNext != null)
            n.mNext.mPrev = n.mPrev;
        else
            mTail = n.mPrev;
        n.mPrev = n.mNext = null;
    }

    void PushFront(Node n)
    {
        n.mNext = mHead;
        mHead?.mPrev = n;
        mHead = n;
        mTail ??= n;
    }

    public bool TryGet(TKey key, out TValue value)
    {
        if (mNodes.TryGetValue(key, let node))
        {
            mStats.mHits++;
            Unlink(node);
            PushFront(node);
            value = node.mValue;
            return true;
        }
        mStats.mMisses++;
        value = default;
        return false;
    }

    public void Set(TKey key, TValue value, int cost = 1)
    {
        if (mNodes.TryAdd(key, ?, let slot))
        {
            let node = new Node() { mKey = key, mValue = value, mCost = cost };
            *slot = node;
            PushFront(node);
            mCost += cost;
        }
        else
        {
            let node = *slot;
            mCost += cost - node.mCost;
            node.mCost = cost;
            node.mValue = value;
            Unlink(node);
            PushFront(node);
        }
        while (mCost > mLimit && mTail != null)
        {
            let last = mTail;
            Unlink(last);
            mCost -= last.mCost;
            mStats.mDropped++;
            OnDrop?.Invoke(last.mKey, last.mValue);
            mNodes.Remove(last.mKey);
            delete last;
        }
    }

    public struct Enumerator : IEnumerator<(TKey key, TValue value)>
    {
        Node mAt;
        public this(Node at) { mAt = at; }

        public Result<(TKey key, TValue value)> GetNext() mut
        {
            if (mAt == null)
                return .Err;
            defer { mAt = mAt.mNext; }
            return .Ok((mAt.mKey, mAt.mValue));
        }
    }

    public Enumerator GetEnumerator() => .(mHead);
}

class Program
{
    static int64 Collatz(int64 n, Cache<int64, int64> known)
    {
        if (n == 1)
            return 0;
        if (known.TryGet(n, let steps))
            return steps;
        let s = 1 + Collatz(n % 2 == 0 ? n / 2 : 3 * n + 1, known);
        known.Set(n, s);
        return s;
    }

    static int Main()
    {
        let cache = scope Cache<StringView, int>(10);
        cache.OnDrop = new (key, value) => Seen.Line(scope $"  dropping {key}={value}");
        cache.Set("a", 1, 4);
        cache.Set("b", 2, 3);
        cache.Set("c", 3, 3);
        cache.TryGet("a", ?);
        cache.Set("d", 4, 2);
        for (let (key, value) in cache)
            Seen.Add(scope $"{key}:{value} ");
        Seen.Line(scope $"cost {cache.Cost}");
        cache.Set("c", 33, 9);
        for (let e in cache)
            Seen.Add(scope $"{e.key}:{e.value} ");
        Seen.Line(scope $"cost {cache.Cost}");
        Seen.Line(cache.TryGet("zz", let gone) ? "there" : scope $"no zz, {gone}");
        Seen.Line(scope $"{cache.mStats}");

        let known = scope Cache<int64, int64>(500);
        int64 best = 0, at = 0;
        for (int64 n in 1...1000)
        {
            let s = Collatz(n, known);
            if (s > best)
                (best, at) = (s, n);
        }
        Seen.Line(scope $"{at} takes {best} steps; {known.Count} kept");
        return Seen.Done(
            "  dropping b=2\n" +
            "d:4 a:1 c:3 cost 9\n" +
            "  dropping a=1\n" +
            "  dropping d=4\n" +
            "c:33 cost 9\n" +
            "no zz, 0\n" +
            "1 hits, 1 misses, 3 dropped (50.0%)\n" +
            "871 takes 178 steps; 500 kept\n");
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
