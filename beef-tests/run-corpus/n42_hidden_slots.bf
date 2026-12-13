// expect: 42
// The same with virtual methods, a virtual one hidden by a new virtual one,
// properties, explicit implementations, default bodies and structs.
using System;
interface IM { int M(); int P { get; set; } int D() => 100; void Bump() mut; }
class A : IM { public int mX = 1; public int mV = 5; public virtual int M() => mX; public int P { get => mV; set { mV = value; } } public void Bump() { mX++; } }
class B : A { public new int mX = 50; public new virtual int M() => mX; public new int P { get => 1000; set { mX = value; } } public int D() => 7; public new void Bump() { mX += 10; } }
class C : B { public override int M() => 77; }
class A2 : A { public override int M() => 9; }
class A3 : A2 { public new int M() => 10; }
class X : IM { public int M() => 1; int IM.M() => 2; public int P { get; set; } int IM.P { get => 22; set { } } public void Bump() {} }
struct S : IM { public int mX; public int M() => mX; public int P { get => mX; set mut { mX = value; } } public void Bump() mut { mX++; } }
struct S2 : S { public new int M() => mX + 1000; public new int P { get => -1; set mut { } } public new void Bump() mut { mX += 100; } }
class Program {
    static int Call<T>(T t) where T : IM => t.M();
    static int GetP<T>(T t) where T : IM => t.P;
    static int GetD<T>(T t) where T : IM => t.D();
    static void SetP<T>(T t, int v) where T : IM { var t; t.P = v; t.P += 1; }
    static void Set2<T>(ref T t, int v) where T : IM { t.P = v; t.Bump(); t.P++; }
    static int F<T>(T t) where T : A => t.mX;
    public static int Main() {
        B b = scope B(); C c = scope C(); A a = b;
        Seen.Line(scope $"{Call(b)} {Call(c)} {Call<A>(b)} {b.M()} {c.M()} {((B)c).M()} {a.M()} {((IM)b).M()}");
        Seen.Line(scope $"{Call(scope A3())} {Call(scope A2())} {scope A3().M()}");
        Seen.Line(scope $"{GetP(b)} {GetD(b)} {((IM)b).D()} {F(b)} {b.mX} {a.mX}");
        SetP(b, 30); Seen.Line(scope $"{b.mX} {a.mV} {a.mX}");
        Set2(ref b, 40); Seen.Line(scope $"{b.mX} {a.mV} {a.mX}");
        X x = scope X(); Seen.Line(scope $"{Call(x)} {x.M()} {GetP(x)} {x.P}");
        S2 s = .(); s.mX = 3; Set2(ref s, 5); Seen.Line(scope $"{Call(s)} {GetP(s)} {s.mX} {s.M()} {GetD(s)}");
        IM i = s; Seen.Line(scope $"{i.M()} {Call(i)} {GetP(i)}"); 
        return Seen.Done(
            "1 1 1 50 77 77 1 1\n" +
            "9 9 10\n" +
            "5 100 100 1 50 1\n" +
            "50 31 1\n" +
            "50 41 2\n" +
            "2 1 22 0\n" +
            "7 7 7 1007 100\n" +
            "7 7 7\n");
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
