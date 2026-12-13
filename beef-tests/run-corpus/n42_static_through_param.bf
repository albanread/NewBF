// expect: 42
// Statics, constants and static properties through a type parameter.
using System;
interface IN { static int sP { get; } }
class A : IN { public static int sN = 4; public static int sP => 3; public const int cK = 8; }
class B : A { public static int F() => sN; }
class Program {
    static int N<T>() where T : A => T.sN;
    static int K<T>() where T : A => T.cK;
    static int P<T>() where T : IN => T.sP;
    static int Q<T>() where T : B => T.F();
    static void S<T>() where T : A { T.sN += 2; T.sN = T.sN * 2; }
    public static int Main() {
        S<B>();
        Seen.Line(scope $"{N<B>()} {N<A>()} {K<A>()} {P<B>()} {Q<B>()}");
        return Seen.Done(
            "12 12 8 3 12\n");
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
