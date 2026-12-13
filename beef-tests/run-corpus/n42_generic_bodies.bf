// expect: 42
// N42: typeof(T) == typeof(X) picks what is compiled; base.M in an extension
// for some types only; for (x in ref e) by GetNextRef; F(.. .(1)); lambdas of
// generic extension methods that differ in their where.
using System;
using System.Collections;

class Bag<T> : IEnumerable<T>
{
    T[] mA = new T[3] ~ delete _;
    public ref T this[int i] => ref mA[i];
    public Enumerator GetEnumerator() => .(this);

    public struct Enumerator : IRefEnumerator<T*>, IEnumerator<T>
    {
        Bag<T> mB;
        int mI = 0;
        public this(Bag<T> b) { mB = b; }
        public Result<T> GetNext() mut { if (mI < 3) return mB.mA[mI++]; return .Err; }
        public Result<T*> GetNextRef() mut { if (mI < 3) return &mB.mA[mI++]; return .Err; }
    }
}

struct Pt { public int mX; public int mY; public this(int x, int y) { mX = x; mY = y; } }

struct Held<T> : IDisposable
{
    public T mV;
    public this(T v) { mV = v; }
    public void Dispose() mut { Seen.Add("held "); }
    public int Add(int a, ref int n) { n++; return a; }
}
extension Held<T> where T : IDisposable
{
    public void Dispose() mut { mV.Dispose(); base.Dispose(); }
    public int Add(int a, ref int n) => base.Add(a, ref n) + 100;
}
struct Inner : IDisposable { public void Dispose() { Seen.Add("inner "); } }

static class Ext
{
    public static int Pairs<A, B, S, R, F>(this A items, B other, F f)
        where A : concrete, IEnumerable<S> where B : concrete, IEnumerable<S> where F : delegate R(S first, S second)
    {
        int n = 0;
        for (let x in items.GetEnumerator()) { f(x, x); n++; }
        return n;
    }
    public static int Pairs<A, E, S, R, F>(this A items, E other, F f)
        where A : concrete, IEnumerable<S> where E : concrete, IEnumerator<S> where F : delegate R(S first, S second) => -1;
    public static int Inside<A, S, B, F, R>(this A items, F f)
        where A : concrete, IEnumerable<S> where B : concrete, IEnumerable<R> where F : delegate B(S) => 1;
    public static int Inside<A, S, E, F, R>(this A items, F f)
        where A : concrete, IEnumerable<S> where E : concrete, IEnumerator<R> where F : delegate E(S) => 2;
}

class Program
{
    static int Size<T>(T v)
    {
        if (typeof(T) == typeof(String))
            return (v as String).Length;
        if (typeof(T) == typeof(List<int>) || typeof(T) == typeof(List<float>))
            return -2;
        if (typeof(T) == typeof(Pt) && limit > 0)
            return ((Pt)v).mX;
        else if (!(typeof(T) != typeof(bool)))
            return 1;
        return -1;
    }
    static int limit = 1;

    static int Count<T>(T v)
    {
        if (typeof(T) == typeof(int[]))
            return (v as int[]).Count;
        return -1;
    }

    static void Put(Pt p) { Seen.Add(scope $"[{p.mX}]"); }

    static int Main()
    {
        // The places an enumerator gives.
        let b = scope Bag<int>();
        int k = 0;
        for (var x in ref b) x = ++k;
        for (var x in ref b) { if (x == 2) continue; x *= 10; }
        for (let x in b) Seen.Add(scope $"{x} ");
        let p = scope Bag<Pt>();
        for (var x in ref p) { x.mX = 4; x.mY++; }
        for (var x in p) x.mX = 9;
        for (let x in p) Seen.Add(scope $"{x.mX}{x.mY} ");
        Seen.Line();

        // What a method is for one type only.
        Seen.Line(scope $"{Size("abc")} {Size(3)} {Size(scope List<int>())} {Size(Pt(7, 8))} {Size(true)} {Size(2.5f)}");
        Seen.Line(scope $"{Count(scope int[](1, 2))} {Count(3)} {Count(Pt(1, 2))}");

        // `base` in an extension for some types only.
        var h = Held<Inner>(.());
        h.Dispose();
        var i = Held<int>(3);
        i.Dispose();
        int n = 0;
        Seen.Line(scope $"{h.Add(1, ref n)} {i.Add(1, ref n)} {n}");

        // What is given is the value.
        let l = scope List<Pt>();
        let made = l.Add(.. .(3, 4));
        let put = Put(.. .(5, 6));
        Seen.Line(scope $"{made.mY} {put.mY} {l.Count}");

        // Two that differ in what another argument, or the lambda's result, is.
        let e = scope List<int>() { 1, 2 };
        let d = scope List<List<int>>() { e, e };
        Seen.Line(scope $"{e.Pairs(e, (x, y) => x * y)} {e.Pairs(e.GetEnumerator(), (x, y) => x * y)} {d.Inside((x) => x)} {d.Inside((x) => x.GetEnumerator())}");
        return Seen.Done(
            "10 2 30 41 41 41 \n" +
            "3 -1 -2 7 1 -1\n" +
            "2 -1 -1\n" +
            "inner held held 101 1 2\n" +
            "[5]4 6 1\n" +
            "2 -1 1 2\n");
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
