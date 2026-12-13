// expect: 42
// N42: new T[n]*(a, b) and its count; () => 3 as a function or a delegate in
// arrays, lists, fields, params and generic calls; a generic call in a field's
// initializer.
using System; using System.Collections;
enum Col { Red, Green, Blue }
class Table { public int32* mP = new int32[3]*(10, 20, 30) ~ delete _; public static char8* sName = new char8[3]*('a', 'b', '\0') ~ delete _; }
class Box<T> { public T mV; public T P { get; set; } public this(T t) { mV = t; } public void Set(T t) { mV = t; } }
class Program
{
    static int Three() => 3;
    static int Run(params function int()[] all) { int n = 0; for (let f in all) n = n * 10 + f(); return n; }
    static T Id<T>(T t) => t;
    static void Twice<T>(T a, T b) { T* p = new T[2]*(a, b); Seen.Add(scope $"{p[0]} {p[1]} "); delete p; }
    static int Sum(int* p, int n) { int s = 0; for (int i < n) s += p[i]; return s; }
    public static int Main()
    {
        // The elements of a raw block, as many as it has or `?` for the rest.
        int* a = new int[3]*(4, 5, 6); Seen.Line(scope $"{a[0]} {a[2]} {Sum(a, 3)}"); delete a;
        int n = 2;
        int8* b = new int8[n]*(1, -2); Seen.Line(scope $"{b[0]} {b[1]}"); delete b;
        Col* c = new [Align(16)] Col[4]*(.Green, .Blue, ?); Seen.Line(scope $"{c[0]} {c[1]} {(int)(void*)c % 16}"); delete c;
        String* s = scope String[2]*("one", "two"); Seen.Line(scope $"{s[0]} {s[1]}");
        (int, Col)* t = scope .[2]*((1, .Blue), (2, .Red)); Seen.Line(scope $"{t[0]} {t[1]}");
        let table = scope Table(); Seen.Line(scope $"{table.mP[2]} {StringView(Table.sName)}");
        Twice(Col.Red, Col.Blue); Twice(1.5, 2); Twice("x", "y"); Seen.Line();
        Seen.Line(scope $"{Sum(scope int[4]*(1, 2, 3, 4), 4)}");
        // The same of arrays.
        int[] w = scope int[4](1, 2, ?); Seen.Line(scope $"{w[1]} {w.Count}"); int[3] z = .(7, ?); Seen.Line(scope $"{z[0]} {z.Count}");
        // Functions and delegates in arrays, lists and fields: `() => 3` gives 3.
        function int()[2] f = .(() => 3, => Three); Seen.Line(scope $"{f[0]()} {f[1]()}"); f[1] = () => 4; Seen.Line(scope $"{f[1]()}");
        function int()[] g = scope .(() => 5, () => 6); g[0] = () => 7; Seen.Line(scope $"{g[0]()} {g[1]()}");
        delegate int()[] d = scope delegate int()[2](scope () => n, scope () => n + 1); Seen.Line(scope $"{d[0]()} {d[1]()}");
        function int(int)* h = scope function int(int)[2]*((x) => x * 2, (x) => x + 1); Seen.Line(scope $"{h[0](5)} {h[1](5)}");
        let l = scope List<function int()>(); l.Add(() => 8); l.Add(() => 9); l[0] = () => 1; Seen.Line(scope $"{l[0]()} {l[1]()}");
        let o = scope Box<function int()>(() => 2); Seen.Add(scope $"{o.mV()} "); o.Set(() => 3); Seen.Add(scope $"{o.mV()} "); o.mV = () => 4; o.P = () => 5; Seen.Line(scope $"{o.mV()} {o.P()}");
        let i = Id<function int()>(() => 6); Seen.Line(scope $"{i()} {Run(() => 1, () => 2, => Three)} {(i)()}");
        Dictionary<int, function int()> m = scope .(); m.Add(1, () => 5); m[2] = () => 6; Seen.Line(scope $"{m[1]()} {m[2]()}");
        return Seen.Done(
            "4 6 15\n" +
            "1 -2\n" +
            "Green Blue 0\n" +
            "one two\n" +
            "(1, Blue) (2, Red)\n" +
            "30 ab\n" +
            "Red Blue 1.5 2 x y \n" +
            "10\n" +
            "2 4\n" +
            "7 3\n" +
            "3 3\n" +
            "4\n" +
            "7 6\n" +
            "2 3\n" +
            "10 6\n" +
            "1 9\n" +
            "2 3 4 5\n" +
            "6 123 6\n" +
            "5 6\n");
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
