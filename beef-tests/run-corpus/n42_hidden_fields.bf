// expect: 42
// A field that hides its base's has storage of its own, and so has a static
// one; a base's static is found through a derived class.
using System;
class A { public int mX = 1; public static int sN = 4; public int Q { get; set; } = 3; public int GetA() => mX * 100 + Q; public String mS = new String("base") ~ delete _; }
class B : A { public new int mX = 50; public static new int sN = 5; public new int Q { get; set; } = 9; public new String mS = new String("derived") ~ delete _; public int GetB() => mX * 100 + Q + base.mX; }
class C : B { public new float mX = 2.5f; public float GetC() => mX; }
struct S { public int mX = 1; public int GetA() => mX; public this() { } }
struct T1 : S { public new int mX = 7; public int GetB() => mX; public this() { } }
class Program {
    static int F<T>(T t) where T : A { t.mX += 5; t.Q += 1; return t.mX * 1000 + t.Q; }
    static int G<T>(T t) where T : S => t.mX;
    static String H<T>(T t) where T : A => t.mS;
    public static int Main() {
        B b = scope B(); A a = b; C c = scope C();
        Seen.Line(scope $"{b.mX} {a.mX} {((A)b).mX} {b.GetA()} {b.GetB()} {b.Q} {a.Q} {A.sN} {B.sN} {C.sN}");
        Seen.Line(scope $"{F(b)} {F<A>(b)} {F(c)} {b.mX} {b.Q}");
        Seen.Line(scope $"{c.mX} {c.GetC()} {c.GetB()} {c.GetA()} {((B)c).mX}");
        Seen.Line(scope $"{a.mS} {b.mS} {H(b)}");
        T1 t = .(); S s = t;
        Seen.Line(scope $"{t.mX} {t.GetA()} {t.GetB()} {s.mX} {G(t)} {sizeof(T1)}");
        b.mX++; b.mX = b.mX + 1; a.mX--; int* p = &b.mX; *p += 1;
        Seen.Line(scope $"{b.mX} {a.mX}");
        var i = scope B() { mX = 77 }; Seen.Line(scope $"{i.mX} {((A)i).mX}");
        return Seen.Done(
            "50 1 1 103 5010 9 3 4 5 5\n" +
            "6004 11005 6004 50 9\n" +
            "2.5 2.5 5015 604 50\n" +
            "base derived base\n" +
            "7 1 7 1 1 16\n" +
            "53 10\n" +
            "50 77\n");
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
