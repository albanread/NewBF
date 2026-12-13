// expect: 42
// N42: this of a struct given to overloads, by ref and by address; types
// nested in a generic one that do not use its parameters.
using System;
using System.Collections;

namespace Program
{
    // What `this` of a struct is when it is passed on, and the types nested in
    // a generic one.
    struct Vec
    {
        public int x, y;

        public this(int x, int y) { this.x = x; this.y = y; }
        public this(Vec from, int by) { x = from.x + by; y = from.y + by; }
        public this(int* from, int by) { x = *from; y = -by; }

        static int Name(String s) => 1;
        static int Name(Vec v) => v.x + v.y;
        static int Kind(void* p) => 1;
        static int Kind(Vec v) => 2;
        static int Kind(Vec* v) => 3;

        static void Grow(ref Vec v, int by) { v.x += by; v.y += by; }
        static void Shrink(Vec* v) { v.x--; v.y--; }

        public int Sum() => Name(this);
        public int Value() => Kind(this);
        public int Address() mut => Kind(&this);
        public Vec Moved(int by) => Vec(this, by);

        public void Change() mut
        {
            Grow(ref this, 10);
            Shrink(&this);
            ref Vec me = ref this;
            me.x *= 2;
            Vec* at = &this;
            at.y = at.x + 1;
        }

        public override void ToString(String to) => to.AppendF("({}, {})", x, y);
    }

    class Pool<T>
    {
        public class Stats
        {
            public static int sMade;
            int mUsed;
            public int Used { get { return mUsed; } set { mUsed = value; sMade++; } }
            public int Free { get; set; }
        }

        public Stats mStats = new .() ~ delete _;
        public Stats Counts => mStats;
    }

    class Program
    {
        static int Main()
        {
            Vec v = .(3, 4);
            Seen.Line(scope $"{v.Sum()} {v.Value()} {v.Address()} {v.Moved(2)}");
            v.Change();
            Seen.Line(scope $"{v}");

            let ints = scope Pool<int>();
            let words = scope Pool<String>();
            ints.Counts.Used = 2;
            ints.Counts.Used = 3;
            words.mStats.Used = 9;
            words.mStats.Free = 1;
            Seen.Line(scope $"{ints.mStats.Used} {words.Counts.Used} {words.Counts.Free}");
            Seen.Line(scope $"{Pool<int>.Stats.sMade} {Pool<String>.Stats.sMade}");
            let stats = scope Pool<float>.Stats();
            stats.Free = 6;
            Seen.Line(scope $"{stats.Free} {Pool<float>.Stats.sMade}");
            return Seen.Done(
            "7 2 3 (5, 6)\n" +
            "(24, 25)\n" +
            "3 9 1\n" +
            "2 1\n" +
            "6 0\n");
        }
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
