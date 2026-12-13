// expect: 42
// N42: a text given to a Span<char8>, a String or a StringView beside a method
// that takes a pointer; constructors the program gives the library's types;
// decltype in scope and new; ?[ on what a call gives.
using System;
using System.Collections;

namespace System
{
    extension String
    {
        public int mMark = 7;

        public this(int n, bool upper) : this()
        {
            for (int i < n)
                Append(upper ? 'A' : 'a');
            mMark = n;
        }
    }

    extension StringView
    {
        public this(StringView s, char8 until) : this(s)
        {
            int at = s.IndexOf(until);
            if (at >= 0)
                this = s.Substring(0, at);
        }
    }
}

namespace System.Collections
{
    extension List<T>
    {
        public this(T a, T b, T c) : this()
        {
            Add(a);
            Add(b);
            Add(c);
        }
    }

    extension Dictionary<TKey, TValue>
    {
        public this(TKey k, TValue v) : this()
        {
            Add(k, v);
        }
    }
}

class Program
{
    class Mine : List<int>
    {
        public this() : base(7, 8, 9) { }
    }

    struct Found
    {
        public int mA;
        public this(char8* p, int n) { mA = n; }
        public this(StringView s, char8 c) { mA = -s.Length; }
        public this(String s, bool b) { mA = 100 + s.Length; }
    }

    class X
    {
        public int mV = 5;
        public int Two(int a, int b) => a * 10 + b;
        public X Next() => this;
    }

    static int Pick(char8* p, int n) => n;
    static int Pick(StringView s, char8 c) => -s.Length;

    static int Sum(Span<char8> s)
    {
        int n = s.Length * 1000;
        for (let c in s)
            n += (int)c - (int)'a';
        return n;
    }

    static Span<char8> Name(bool long) => long ? "four" : "x";
    static int[] Nothing() => null;
    static int[] Some() => new int[](3, 4, 5);

    static int Main()
    {
        // A text for a Span<char8>.
        String t = scope .("bcd");
        StringView v = "cc";
        String none = null;
        Seen.Line(scope $"{Sum("abc")} {Sum(t)} {Sum(v)} {Sum(none)} {Sum("a" + "b")} {Sum("")}");
        Span<char8> f = "ab";
        f[0].ToString(.. scope .());
        Seen.Add(scope $"{f.Length} ");
        f = t;
        f[0] = 'z';
        Seen.Line(scope $"{t} {Name(true).Length} {Name(false).Length}");

        // A text and the pointer that another takes.
        Found a = .("ab", ';'), b = .("ab", 3), c = .("ab", true);
        Seen.Line(scope $"{a.mA} {b.mA} {c.mA} {Pick("abc", 'x')} {Pick("abc", 4)} {Pick("a" + "b", 'x')}");

        // Constructors that the program gives the library's types.
        String s = scope String(4, true);
        String u = scope .(2, false);
        StringView w = .("ab;cd", ';');
        Seen.Line(scope $"{s} {s.mMark} {u} {u.mMark} {scope String().mMark} {w}");
        let l = scope List<int>(1, 2, 3);
        let d = scope Dictionary<int, int>(5, 6);
        let m = scope Mine();
        Seen.Line(scope $"{l.Count} {l[2]} {d[5]} {m.Count} {m[2]}");

        // What a variable is, made again.
        X x = scope X();
        let y = scope decltype(x)();
        decltype(x) z = y;
        let o = new decltype(z.Next())();
        let k = scope List<decltype(x)>();
        k.Add(o);
        let j = scope decltype(k)();
        Seen.Line(scope $"{y.mV} {z.mV} {k[0].mV} {j.Count}");
        delete o;

        // A method itself, and a ?[ on what a call gives.
        delegate int(int, int) g = scope => x.Two;
        let some = Some();
        defer delete some;
        Seen.Line(scope $"{g(1, 2)} {some[2]} {Nothing()?[1] == null} {(Nothing()?[1]).GetValueOrDefault()}");
        return Seen.Done(
            "3003 3006 2004 0 2001 0\n" +
            "2 zcd 4 1\n" +
            "-2 3 102 -3 4 -2\n" +
            "AAAA 4 aa 2 7 ab\n" +
            "3 3 6 3 9\n" +
            "5 5 5 0\n" +
            "12 5 True 0\n");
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
