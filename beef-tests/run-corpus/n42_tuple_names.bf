// expect: 42
// N42: the names of what a tuple and a nullable hold.
using System; using System.Collections;
enum Col { Red, Green, Blue }
class H<T> { public T v; public this(T t) { v = t; } public void Show() { Seen.Add(scope $"{v} "); } public T Get() => v; }
class Program {
    static void Gen<T>(T t) { Seen.Add(scope $"{t} "); Seen.Add(scope $"{t}"); Seen.Add(" "); Object o = scope box t; Seen.Add(scope $"{o} "); T w = t; Seen.Add(scope $"{w} "); }
    static void Ls<T>(List<T> l) { for (let x in l) Seen.Add(scope $"{x} "); Seen.Add(scope $"{l[0]} "); let y = l[0]; Seen.Add(scope $"{y} "); Gen(y); H<T> h = scope .(y); h.Show(); Seen.Add(scope $"{h.Get()} {h.v} "); }
    public static int Main() {
        Gen((Col.Green, 'h', 3)); Gen((c: Col.Green, (uint8)65)); Gen((1, 2)); Seen.Line();
        (Col, (char8, Col), int) d = (.Blue, ('x', .Red), 3); Gen(d); Seen.Add(scope $"{d} "); Seen.Line();
        List<(Col c, char8 h)> l = scope .(); l.Add((.Green, 'q')); Ls(l); Seen.Add(scope $"{l[0]} "); for (let x in l) Seen.Add(scope $"{x} "); Seen.Line();
        List<(Col c, int32 h)> l2 = scope .(); l2.Add((.Green, 1)); Ls(l2); Seen.Line();
        Col? n = .Green; Gen(n); if (n case let y) Seen.Add(scope $"{y} "); let z = n; Seen.Add(scope $"{z} "); Gen(z); Seen.Line();
        (Col, int)? m = (.Green, 3); Seen.Add(scope $"{m} {m.Value} "); Gen(m); Gen(m.Value); Seen.Line();
        Seen.Line(); return Seen.Done(
            "(Green, h, 3) (Green, h, 3) (Green, h, 3) (Green, h, 3) (Green, 65) (Green, 65) (Green, 65) (Green, 65) (1, 2) (1, 2) (1, 2) (1, 2) \n" +
            "(Blue, (x, Red), 3) (Blue, (x, Red), 3) (Blue, (x, Red), 3) (Blue, (x, Red), 3) (Blue, (x, Red), 3) \n" +
            "(Green, q) (Green, q) (Green, q) (Green, q) (Green, q) (Green, q) (Green, q) (1, q) (Green, q) (Green, q) (Green, q) (Green, q) \n" +
            "(Green, 1) (Green, 1) (Green, 1) (Green, 1) (Green, 1) (Green, 1) (Green, 1) (1, 1) (Green, 1) (Green, 1) \n" +
            "Green Green Green Green Green Green Green Green Green Green \n" +
            "(Green, 3) (Green, 3) (Green, 3) (Green, 3) (Green, 3) (Green, 3) (Green, 3) (Green, 3) (Green, 3) (Green, 3) \n" +
            "\n");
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
