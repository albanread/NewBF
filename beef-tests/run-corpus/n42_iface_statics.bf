// expect: 42
// N42: static methods with a body in an interface.
using System;
using System.Collections;

namespace Program
{
    // A static method with a body in an interface belongs to each type that
    // implements it: `Self` and the others it calls are that type's.
    interface IReadable
    {
        public enum Fault { case Empty; case Wrong(int at); }

        static Self Default();
        static Result<Self> Read(StringView text);
        static Self ReadOr(StringView text)
        {
            // The type's own reading, and its own default.
            if (Read(text) case .Ok(let val))
                return val;
            return Default();
        }
        static Result<Self, Fault> ReadAll(StringView text)
        {
            if (text.IsEmpty)
                return .Err(.Empty);
            switch (Read(text))
            {
            case .Ok(let val): return .Ok(val);
            case .Err: return .Err(.Wrong(text.Length));
            }
        }
        static int Rank() => 1;
    }

    interface IRanked : IReadable
    {
        static int Twice() => Rank() * 2;
    }

    struct Celsius : IReadable
    {
        public int mDegrees;
        public this(int degrees) { mDegrees = degrees; }
        public static Self Default() => .(-273);
        public static Result<Self> Read(StringView text)
        {
            if (int.Parse(text) case .Ok(let n)) return .Ok(.(n));
            return .Err;
        }
        public override void ToString(String to) => to.AppendF("{}C", mDegrees);
    }

    struct Door : IRanked
    {
        public bool mOpen;
        public static Self Default() => default;
        public static Result<Self> Read(StringView text)
        {
            Door d = .();
            d.mOpen = text == "open";
            if (!d.mOpen && text != "shut") return .Err;
            return .Ok(d);
        }
        public static int Rank() => 21;
        public override void ToString(String to) => to.Append(mOpen ? "open" : "shut");
    }

    class Program
    {
        static void Show<T>(StringView text) where T : IReadable, struct
        {
            let one = T.ReadOr(text);
            Seen.Add(scope $"{one} {T.Rank()} ");
            switch (T.ReadAll(text))
            {
            case .Ok(let val): Seen.Line(scope $"read {val}");
            case .Err(let why): Seen.Line(why case .Wrong(let at) ? scope $"wrong {at}" : "empty");
            }
        }

        static int Doubled<T>() where T : IRanked => T.Twice();

        static int Main()
        {
            Show<Celsius>("20");
            Show<Celsius>("warm");
            Show<Door>("open");
            Show<Door>("");
            Seen.Line(scope $"{Doubled<Door>()}");
            return Seen.Done(
            "20C 1 read 20C\n" +
            "-273C 1 wrong 4\n" +
            "open 21 read open\n" +
            "shut 21 empty\n" +
            "42\n");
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
