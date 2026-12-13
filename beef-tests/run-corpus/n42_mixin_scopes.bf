// expect: 42
// N42: what a mixin defers or makes with scope ends with it, with scope:mixin
// and defer:mixin at the end of the scope it was called in.
using System; using System.Collections;
class X { public int mV; public this(int v) { mV = v; } public ~this() { Seen.Add(scope $"~X{mV} "); } public void P(params int[] a) { mV += a.Count; } }
class Program
{
    static mixin A(int a) { let x = scope X(a); Seen.Add(scope $"{x.mV} "); }
    static mixin B(int a) { scope:mixin X(a) }
    static mixin C(int a) { let x = scope X(a); x.mV + 1 }
    static mixin D(int a) { X x = null; if (a > 0) x = scope:mixin X(a); x }
    static mixin E(int a) { defer Seen.Add(scope $"d{a} "); Seen.Add("e "); }
    static mixin G(int a) { let x = scope X(a); if (a > 1) return 0; }
    static mixin I(int a) { for (int i < 2) { scope:mixin X(a + i); } Seen.Add("i "); }
    static mixin L(int a) { List<X> l = scope .(); for (int i < a) l.Add(scope:mixin X(i)); l[0] }
    static mixin N(int a) { scope:mixin X(a)..P(1, 2) }
    static mixin Q(int a) { if (a > 0) defer:mixin Seen.Add(scope $"q{a} "); a + 1 }
    static mixin Str(int a) { scope:mixin $"v{a}" }
    static mixin Arr(int a) { scope:mixin int[a] }
    static mixin Raw(int a) { let p = scope:mixin int[a]*; p[0] = a; p }
    static mixin Both(int a) { let x = B!(a); let y = scope X(a + 1); int s = x.mV + y.mV; s }
    static int F(int a) => B!(a).mV;
    static int H(int a) { G!(a); Seen.Add("h "); return 1; }
    static int M(int a) { X x = null; if (a > 0) { x = scope:: X(a)..P(1, 2); Seen.Add("in "); } return x.mV; }
    static void S(StringView what) { Seen.Add(scope $"\n{what}: "); }
    static void Scopes()
    {
        S("A"); { A!(3); Seen.Add("b "); }
        S("B"); { let x = B!(3); Seen.Add(scope $"{x.mV} "); } Seen.Add("after ");
        S("C"); { int x = C!(3); Seen.Add(scope $"{x} "); }
        S("D"); { let x = D!(3); Seen.Add(scope $"{x.mV} "); let y = D!(0); Seen.Add(scope $"{y == null} "); }
        S("E"); { E!(3); Seen.Add("b "); }
        S("G"); Seen.Add(scope $"{H(1)} {H(5)} ");
        S("I"); { I!(3); Seen.Add("b "); }
        S("L"); { let x = L!(3); Seen.Add(scope $"{x.mV} "); }
        S("N"); { let x = N!(3); Seen.Add(scope $"{x.mV} "); }
        S("Q"); { int x = Q!(3); int y = Q!(0); Seen.Add(scope $"{x + y} "); }
        S("Str"); { let s = Str!(4); Seen.Add(s); Seen.Add(scope $" {Arr!(4).Count} {Raw!(5)[0]} "); }
        S("Both"); { int x = Both!(3); Seen.Add(scope $"{x} "); }
        S("F"); Seen.Add(scope $"{F(2)} ");
        S("M"); Seen.Add(scope $"{M(2)} ");
    }
    static void Loops()
    {
        S("for"); for (int i < 3) { if (i == 1) { let x = B!(i); continue; } let y = B!(i + 5); if (i == 2) break; Seen.Add("l "); }
        S("condition"); int v = 0; while (B!(v).mV < 2) { v++; Seen.Add("w "); }
        S("no braces"); for (int i < 2) scope X(i);
        let l = scope List<int>() { 4, 5 };
        for (let i in l) scope X(i);
        for (let i in l) defer Seen.Add(scope $"{i} ");
        if (l.Count == 2) defer:scope Seen.Add("last ");
        if (l.Count == 2) defer:: Seen.Add("very last ");
        Seen.Add("e ");
    }
    static void Order()
    {
        S("order"); defer Seen.Add("1 "); Q!(2); X x = scope X(3); Q!(4); X y = B!(5); defer Seen.Add("6 "); Seen.Add(scope $"{x.mV + y.mV} ");
    }
    public static int Main()
    {
        Scopes(); Loops(); Order(); Seen.Line();
        return Seen.Done(
            "\n" +
            "A: 3 ~X3 b \n" +
            "B: 3 ~X3 after \n" +
            "C: ~X3 4 \n" +
            "D: 3 True ~X3 \n" +
            "E: e d3 b \n" +
            "G: ~X1 h ~X5 1 0 \n" +
            "I: i b ~X4 ~X3 \n" +
            "L: 0 ~X2 ~X1 ~X0 \n" +
            "N: 5 ~X5 \n" +
            "Q: 5 q3 \n" +
            "Str: v4 4 5 \n" +
            "Both: ~X4 ~X3 7 \n" +
            "F: ~X2 2 \n" +
            "M: in ~X4 4 \n" +
            "for: l ~X5 ~X1 ~X7 \n" +
            "condition: w w \n" +
            "no braces: ~X0 ~X1 ~X4 ~X5 4 5 e very last last ~X2 ~X1 ~X0 \n" +
            "order: 8 6 ~X5 q4 ~X3 q2 1 \n");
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
