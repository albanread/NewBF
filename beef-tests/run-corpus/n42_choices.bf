// expect: 42
// N42: overloads a text goes to, case when, default(T) of a T?, a struct
// beside a number in ?:, methods of fixed-size arrays, inferred const
// parameters.
using System;
using System.Collections;

namespace Program
{
    // Which overload a text goes to, `case when`, defaults of a T?, a struct
    // beside a number, the methods of a fixed-size array, const parameters
    // inferred.
    interface IDraw { void Draw(); }
    class Shape : IDraw { public void Draw() { } }

    class Label
    {
        public int mKind;
        public this(Shape s) { mKind = 1; }
        public this(StringView s) { mKind = 2; }
        public int this[IDraw d] => 1;
        public int this[StringView s] => 2;
        public static int operator+(Label a, Shape b) => 1;
        public static int operator+(Label a, StringView b) => 2;
    }

    struct Money
    {
        public int mPence;
        public this(int pence) { mPence = pence; }
        public static implicit operator Money(int pounds) => .(pounds * 100);
    }

    struct Grid<T, W> where W : const int
    {
        public T[W] mRow;
        public Grid<T, W> Plus(Grid<T, W> other) => this;
        public String Text() => new $"{W * 2} wide twice";
    }

    class Held<T> where T : struct
    {
        public T? mValue = default(T);
        public void Clear() { mValue = null; }
        public void Reset() { mValue = default(T); }
    }

    class Program
    {
        static int Put(String to, IDraw d) => 1;
        static int Put(String to, StringView s) => 2;
        static int Width<T, N>(Grid<T, N> g) where N : const int => N;

        static StringView Size(int n)
        {
            switch (n)
            {
            case 0, 1: return "tiny";
            case when n < 0: return "below";
            case when n >= 100, 50: return "large";
            default: return "middling";
            }
        }

        static Money Price(List<Money> all, int i) => i < all.Count ? all[i] : 5;

        static int Main()
        {
            String to = scope .();
            let label = scope Label("x");
            Label other = scope .("y");
            Seen.Line(scope $"{Put(to, "text")} {Put(to, scope Shape())} {label.mKind} {other.mKind} {label["a"]} {label + "b"}");

            for (let n in int[?](1, -4, 100, 50, 7))
                Seen.Add(scope $"{Size(n)} ");
            Seen.Line();

            int? zero = default(int);
            int? none = default(int?);
            let held = scope Held<float>();
            Seen.Add(scope $"{zero.HasValue} {none.HasValue} {held.mValue.HasValue} ");
            held.Clear();
            Seen.Add(scope $"{held.mValue.HasValue} ");
            held.Reset();
            Seen.Line(scope $"{held.mValue.HasValue}");

            let prices = scope List<Money>() { .(250) };
            let cheap = prices.Count > 4 ? prices[4] : 1;
            Seen.Line(scope $"{Price(prices, 0).mPence} {Price(prices, 1).mPence} {cheap.mPence}");

            bool[4] seen = default;
            seen.SetAll(true);
            seen[2] = false;
            int[2][3] table = default;
            table[1].SetAll(8);
            Seen.Line(scope $"{seen.IndexOf(false)} {seen.Contains(true)} {table[1][2]} {table[0].Contains(8)}");

            Grid<char8, 12> grid = default;
            let wide = grid.Plus(grid).Text();
            Seen.Line(scope $"{Width(grid)} {wide}");
            delete wide;
            Seen.Line(scope $"{DateTime(2026, 5, 4, 3, 2, 1):HH:mm} {DateTime(2026, 5, 4):yyyy-MM-dd}");
            return Seen.Done(
            "2 1 2 2 2 2\n" +
            "tiny below large large middling \n" +
            "True False True False True\n" +
            "250 500 100\n" +
            "2 True 8 False\n" +
            "12 24 wide twice\n" +
            "03:02 2026-05-04\n");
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
