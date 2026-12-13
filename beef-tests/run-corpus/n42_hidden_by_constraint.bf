// expect: 42
// Generic code means the member its constraint names: a class that hides it
// with `new` is reached through the interface (or the base class) all the
// same. The answers are upstream's: an interface's method is the one of the
// nearest base that declares the interface.
using System;
using System.Collections;
interface IM { int M(); int P { get; } }
class A : IM { public int M() => 1; public int P => 10; }
class B : A { public new int M() => 2; public new int P => 20; }
class C : A, IM { public new int M() => 3; public new int P => 30; }
interface IS { static int S(); int Two(int a); }
class D : IS { public static int S() => 1; public int Two(int a) => a; }
class E : D { public static new int S() => 2; public new int Two(int a) => a * 2; }
struct SA : IM { public int M() => 4; public int P => 40; }
struct SB : SA { public new int M() => 5; public new int P => 50; }
class G<T> where T : IM { public static int Go(T t) => t.M() + t.P; }
class H<T> where T : IM { public T mT; public int Go() => mT.M() + mT.P; }
class Program {
    static int Call<T>(T t) where T : IM => t.M() + t.P;
    static int CallS<T>(T t) where T : IS => T.S() * 100 + t.Two(7);
    static int CallB<T>(T t) where T : B => t.M() + t.P;
    static int CallA<T>(T t) where T : A => t.M() + t.P;
    static int CallAI<T>(T t) where T : A, IM => t.M() + t.P;
    static int CallI(IM t) => t.M() + t.P;
    static int Lst<T>(List<T> t) where T : IM { int n = 0; for (var x in t) n += x.M(); return n; }
    public static int Main() {
        B b = scope B(); C c = scope C();
        Seen.Line(scope $"{Call(b)} {Call(c)} {Call<A>(b)} {CallI(b)} {CallI(c)} {b.M()}");
        Seen.Line(scope $"{CallS(scope E())} {CallB(b)} {CallA(b)} {CallA(c)} {CallAI(b)} {CallAI(c)}");
        SB sb = .();
        Seen.Line(scope $"{Call(sb)} {CallI((IM)sb)}");
        Seen.Line(scope $"{G<B>.Go(b)} {G<C>.Go(c)} {G<SB>.Go(sb)}");
        H<B> h = scope .(); h.mT = b; Seen.Line(h.Go());
        List<B> l = scope .(); l.Add(b); Seen.Line(Lst(l));
        return Seen.Done(
            "11 33 11 11 33 2\n" +
            "107 22 11 11 11 11\n" +
            "44 44\n" +
            "11 33 44\n" +
            "11\n" +
            "1\n");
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
