// expect: 42
// Overloads that take a delegate or a function of different types, given a
// lambda: the one it compiles as is meant, and of two that differ in what they
// return the one that returns what it gives. With virtual and interface
// methods, extension methods, constructors and a lambda inside another.
using System;
using System.Collections;
delegate int IntOf(String s);
delegate int IntIn(int n);
class Shop {
    delegate void(int) mInt ~ delete _; delegate void(String) mText ~ delete _;
    public void On(delegate void(int) d) { delete mInt; mInt = d; }
    public void On(delegate void(String) d) { delete mText; mText = d; }
    public void Fire() { mInt(7); mText("seven"); }
    public this() {}
    public this(delegate void(int) d, int n) { d(n); }
    public this(delegate void(String) d, String n) { d(n); }
}
class Base { public virtual int V(delegate int(int) f) => f(1); public virtual int V(delegate int(String) f) => f("base"); }
class Der : Base { public override int V(delegate int(int) f) => f(2); public override int V(delegate int(String) f) => f("derived"); }
interface IV { int W(delegate int(int) f); int W(delegate int(String) f); }
class Im : IV { public int W(delegate int(int) f) => f(5); public int W(delegate int(String) f) => f("im"); }
static class Ext { public static int Many(this List<int> l, delegate bool(int) f) { int n = 0; for (var x in l) if (f(x)) n++; return n; } 
 public static int Many(this List<int> l, delegate bool(int, int) f) { int n = 0; for (int i < l.Count) if (f(l[i], i)) n++; return n; } }
class Program {
    static int Named(IntOf f) => f("abc");
    static int Named(IntIn f) => f(40);
    static void Run(delegate void() a) { a(); }
    static void Run(delegate int() a) { Seen.Line(scope $"int {a()}"); }
    static int Two(delegate int(int) a, int n) => a(n);
    static int Two(delegate int(String) a, String n) => a(n);
    static int Deep(delegate int(int) f) => f(1) + 1000;
    static int Deep(delegate int(String) f) => f("xyz") + 2000;
    static int Plus(int n) => n + 1;
    static int Len(String s) => s.Length;
    public static int Main() {
        int k = 3; String log = scope .();
        Seen.Line(scope $"{Named(scope (s) => s.Length + k)} {Named(scope (s) => s * k)}");
        Run(scope () => { log.Append("ran "); });
        Run(scope () => 5);
        Run(scope () => { return 6; });
        Seen.Line(scope $"{Two(scope (x) => x + 1, 4)} {Two(scope (x) => x.Length + 1, "four")}");
        Seen.Line(scope $"{Deep(scope (a) => Deep(scope (b) => b.Length) + a)}");
        Seen.Line(scope $"{Deep(scope => Plus)} {Deep(scope => Len)}");
        delegate int(int) d = scope (x) => x * 100; Seen.Line(scope $"{Deep(d)}");
        Shop s = scope .();
        s.On(new (n) => { log.AppendF("{} ", n + 1); });
        s.On(new (t) => { log.Append(t.Length); log.Append(t); });
        s.Fire(); Seen.Line(log);
        scope Shop(scope (t) => { Seen.Line(t.Length); }, "hello");
        scope Shop(scope (t) => { Seen.Line(t * 2); }, 8);
        Base b = scope Der(); Seen.Line(scope $"{b.V(scope (x) => x + 1)} {b.V(scope (x) => x.Length)}");
        IV v = scope Im(); Seen.Line(scope $"{v.W(scope (x) => x + 1)} {v.W(scope (x) => x.Length)}");
        List<int> l = scope .() { 5, 1, 0 };
        Seen.Line(scope $"{l.Many(scope (x) => x > 0)} {l.Many(scope (x, i) => x > i)}");
        return Seen.Done(
            "6 120\n" +
            "int 5\n" +
            "int 6\n" +
            "5 5\n" +
            "3004\n" +
            "1002 2003\n" +
            "1100\n" +
            "ran 8 5seven\n" +
            "5\n" +
            "16\n" +
            "3 7\n" +
            "6 2\n" +
            "2 1\n");
    }
}

/// Keeps the lines written, and at the end compares them with what they should be.
static class Seen {
    static String sText = new String() ~ delete _;
    public static void Line(StringView s) { sText.Append(s); sText.Append('\n'); }
    public static void Line(int n) { sText.AppendF("{}\n", n); }
    public static int Done(StringView want) {
        if (sText == want) return 42;
        Console.WriteLine("got:");
        Console.WriteLine(sText);
        return 1;
    }
}
