// expect: 42
// N42: what a condition declares and where its name holds, names compared in
// patterns, (void)F(), arrays of tuples, globals of a namespace.
using System;
using System.Collections;
using System.Threading;

namespace Parts
{
    static
    {
        public static int32 sSum;
        public static char8* sWord = "word";
    }
}

namespace Program
{
    using Parts;

    enum Shape
    {
        case Dot;
        case Line(int length, int width);
    }

    class Box<T>
    {
        public T mValue;

        public class Lid
        {
            public int mSize = 3;
            public int Size { get { return mSize; } set { mSize = value * 2; } }
            public int Twice => mSize * 2;
        }
    }

    class Node
    {
        public int mKey;
        public this() {}
        public this(int key) { mKey = key; }
    }

    class Program
    {
        static int sCalls;

        static int Count()
        {
            return ++sCalls;
        }

        static void Show<T>(T value)
        {
            Seen.Line(scope $"{typeof(T)} {value}");
        }

        static int Main()
        {
            // A bare name in a pattern is compared, not declared.
            Shape shape = .Line(8, 2);
            int width = 3;
            Seen.Line(scope $"{shape case .Line(let a, width)} {shape case .Line(?, 2)}");
            width = 2;
            if (shape case .Line(let length, width))
                Seen.Line(scope $"length {length}");

            // `(void)F();` calls F, and `(void)n;` leaves n alone.
            int n = 5;
            (void)n;
            (void)Count();
            (void)Count();
            Seen.Line(scope $"{n} {sCalls}");

            // What a condition declares, after the `if`.
            let ages = scope Dictionary<StringView, int>() { ("Ann", 41), ("Bob", 7) };
            if (!ages.TryGetValue("Ann", let ann))
                return 1;
            Show(ann);

            // Behind `&&` it is for the `if` alone; outside, the name is another's.
            StringView bob = "Robert";
            if (ann > 40 && ages.TryGetValue("Bob", let bob))
                Show(bob);
            Show(bob);
            for (int i < 2)
            {
                ages.TryGetValue("Bob", var age);
                age += i;
                Show(age);
            }

            // The type of what a namespace holds, for inference.
            Interlocked.Add(ref sSum, 4);
            Show(sSum);
            Show(StringView(sWord));

            // Arrays of tuples and of generic types, each with its values.
            (char8, Node)[2] marks = (char8, Node)[2](('a', scope Node(1)), ('b', scope Node(2)));
            for (let mark in marks)
                Seen.Add(scope $"{mark.0}{mark.1.mKey} ");
            let pairs = (int, char8)[?]((1, 'x'), (2, 'y'));
            Seen.Line(scope $"{pairs.Count} {pairs[1].1}");

            // A property of a type nested in a generic one.
            let lid = scope Box<int>.Lid();
            lid.Size = 4;
            Seen.Line(scope $"{lid.Size} {lid.Twice}");

            // Text and spans.
            StringView text = "beside the sea";
            char8[6] part = default;
            text.Slice(7, 3).CopyTo(part);
            Seen.Line(scope $"{part[0]}{part[1]}{part[2]}");
            int[5] order = .(4, 1, 5, 3, 2);
            Span<int> all = order;
            all.Sort(scope (l, r) => l <=> r);
            all.Slice(0, 3).Reverse();
            for (let v in order)
                Seen.Add(scope $"{v}");
            Seen.Line();
            return Seen.Done(
            "False True\n" +
            "length 8\n" +
            "5 2\n" +
            "int 41\n" +
            "int 7\n" +
            "System.StringView Robert\n" +
            "int 7\n" +
            "int 8\n" +
            "int32 4\n" +
            "System.StringView word\n" +
            "a1 b2 2 y\n" +
            "8 16\n" +
            "the\n" +
            "32145\n");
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
