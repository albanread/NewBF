// expect: 42
// N42: the destructor of a delegate, new () => A ~ B: called when the delegate
// is deleted or its scope ends, with captures of its own.
using System; using System.Collections;
class Word { public String mS; public this(String s) { mS = s; } public ~this() { Seen.Add(scope $"~{mS} "); } }
class Button { public delegate void(int) mHit ~ delete _; public Event<delegate void()> mEnd ~ _.Dispose(); }
class Program
{
    static delegate void() Counter(int from) { int n = from; return new () => { n++; Seen.Add(scope $"{n} "); } ~ { Seen.Line("counter done"); }; }
    static void Use(delegate int(int) f) { Seen.Add(scope $"{f(2)} "); }
    public static int Main()
    {
        int a = 10, b = 20;
        {
            delegate void() dlg = scope [&] () => { a++; } ~ { b++; };
            dlg(); dlg();
            Seen.Add(scope $"{a} {b}, ");
        }
        Seen.Line(scope $"{a} {b}");
        delegate void() dlg = new [&] () => { a += 100; } ~ { b += 200; };
        dlg(); Seen.Add(scope $"{a} {b}, "); delete dlg; Seen.Line(scope $"{a} {b}");
        // What a delegate took with it goes with it.
        let w = new Word("w");
        delegate int(int) f = new (x) => x + w.mS.Length ~ delete w;
        Use(f); Use(f); delete f; Seen.Line();
        let c = Counter(5); c(); c(); delete c;
        // Without captures, in a list, in a field, in an event.
        { delegate void() e = scope () => { Seen.Add("plain "); } ~ { Seen.Line("end"); };
        e(); }
        List<delegate void()> all = new .();
        for (int i < 3) { delegate void() d = new () => { Seen.Add(scope $"{i} "); } ~ { Seen.Add(scope $"-{i} "); }; all.Add(d); }
        for (let d in all) d();
        DeleteContainerAndItems!(all);
        Seen.Line();
        let button = new Button();
        button.mHit = new (n) => { a = n; } ~ { Seen.Add("hit "); };
        button.mEnd.Add(new () => { Seen.Add("clicked "); } ~ { Seen.Add("event "); });
        button.mHit(3); button.mEnd(); Seen.Add(scope $"{a} "); delete button;
        Seen.Line();
        for (int i < 2) { delegate void() d = scope () => { Seen.Add(scope $"{i} "); } ~ { Seen.Add(scope $"~{i} "); }; d(); }
        Seen.Line();
        return Seen.Done(
            "12 20, 12 21\n" +
            "112 21, 112 221\n" +
            "3 3 ~w \n" +
            "6 7 counter done\n" +
            "plain end\n" +
            "0 1 2 -0 -1 -2 \n" +
            "clicked 112 event hit \n" +
            "0 ~0 1 ~1 \n");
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
