// expect: 42
// N42: scope:LABEL, defer:LABEL, M!:LABEL() and M!::(); what the type
// parameter of a mixin is called; interfaces and void in typeof.
using System; using System.Collections;
enum Col { Red, Green, Blue }
interface IShape { void Draw(); }
class X { public int mV; public this(int v) { mV = v; } public ~this() { Seen.Add(scope $"~X{mV} "); } }
class Program
{
    static mixin B(int a) { scope:mixin X(a) }
    static mixin Via(int a) { B!:mixin(a) }
    static mixin Late(int a) { defer:mixin Seen.Add(scope $"late{a} "); }
    static void Func() { Seen.Add("func "); }
    // What a mixin's `T` is called.
    static mixin Name<T>(int x) { Seen.Add(scope $"{typeof(T)} "); }
    static mixin Show<T>(T x) { Seen.Add(scope $"{x} {typeof(T)} "); }
    static mixin First<T>(List<T> x) { Seen.Add(scope $"{x[0]} {typeof(T)} "); }
    static void G<T>(T t) { Name!<T>(1); Show!(t); Show!<T>(t); }
    static void Print<T>(T t) { Seen.Add(scope $"{t} "); let s = scope String(); s.AppendF("{} ", t); Seen.Add(s); }
    static void Method(Col a)
    {
        String str = null;
        if (a == .Green) { let x = B!::(1); str = scope:: $"text{x.mV}"; Late!::(1); }
        function void() func = => Func;
        { defer:: func.Invoke(); defer:: func(); let e = Col.Blue; defer:: Seen.Add(scope $"{e} "); }
        Seen.Add(scope $"{str} ");
    }
    public static int Main()
    {
        Method(.Green); Seen.Line();
        X x = null;
        A: for (int i < 2)
        {
            for (int j < 2) { x = scope:A X(i * 10 + j); if (j == 1 && i == 1) break A; }
            Seen.Add("l ");
        }
        Seen.Line();
        A: { { x = scope:A X(1); let y = B!:A(2); defer:A Seen.Add(scope $"{x.mV + y.mV} "); Late!:A(5); } Seen.Add("in "); }
        Seen.Line();
        for (int k < 2) A: for (int i < 2) { scope:A X(k * 10 + i); if (i == 0) continue A; Seen.Add("r "); }
        Seen.Line();
        A: switch (x == null) { case false: { scope:A X(1); } Seen.Add("g "); default: }
        A: while (true) { { scope:A X(1); } break; }
        B: do { scope:B X(2); } while (false);
        C: for (let i in scope int[](1, 2)) { scope:C X(i); Seen.Add("i "); }
        Seen.Line();
        { let y = Via!(3); Seen.Add(scope $"{y.mV} "); }
        Seen.Line();
        Col a = .Green;
        Name!<Col>(1); Name!<char8>(1); Name!<int*>(1); Name!<Col[]>(1); Name!<X>(1); Name!<IShape>(1); Name!<void>(1);
        Show!(a); Show!<Col>(.Blue); Show!('c'); Show!(uint8(7)); First!(scope List<Col>() { .Blue });
        Seen.Line();
        G(a); G("a"); G(3); G('x');
        Seen.Line();
        Print(scope int[](1, 2)); Print(scope int[](1));
        Seen.Line(scope $"{typeof(IShape).IsInterface} {typeof(IShape) == typeof(X)}");
        return Seen.Done(
            "text1 Blue func func late1 ~X1 \n" +
            "l ~X11 ~X10 ~X1 ~X0 \n" +
            "in late5 3 ~X2 ~X1 \n" +
            "r ~X1 ~X0 r ~X11 ~X10 \n" +
            "g ~X1 ~X1 ~X2 i i ~X2 ~X1 \n" +
            "3 ~X3 \n" +
            "Col char8 int* Col[] X IShape void Green Col Blue Col c char8 7 uint8 Blue Col \n" +
            "Col Green Col Green Col System.String a System.String a System.String int 3 int 3 int char8 x char8 x char8 \n" +
            "int[] int[] int[] int[] True False\n");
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
