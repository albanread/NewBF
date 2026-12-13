// expect: 42
// The same with functions, and by the number of parameters.
using System;
class Program {
    static int F(delegate int(int) f) => f(1);
    static int F(delegate int(String) f) => f("abcd") * 10;
    static void G(delegate void(int) f) { f(1); }
    static void G(delegate void(String) f) { f("gg"); }
    static int H(delegate int(int) f) => f(1);
    static int H(delegate bool(int) f) => f(1) ? 100 : 200;
    static int K(delegate int(int a) f) => 1;
    static int K(delegate int(int a, int b) f) => 2;
    static int Q(function int(int) f) => f(3);
    static int Q(function int(String) f) => f("xy");
    public static int Main() {
        Out.Line(F(scope (s) => s.Length));
        Out.Line(F(scope (s) => s + 1));
        Out.Line(F(scope (s) => s.Length));
        Out.Line(H(scope (a) => a > 0));
        Out.Line(H(scope (a) => a + 5));
        Out.Line(K(scope (a, b) => a));
        Out.Line(Q((s) => s.Length));
        Out.Line(Q((s) => s + 1));
        G(scope (x) => { Out.Line(x.Length); });
        return Out.Done(
            "40\n" +
            "2\n" +
            "40\n" +
            "100\n" +
            "6\n" +
            "2\n" +
            "2\n" +
            "4\n" +
            "2\n");
    }
}

/// Keeps the lines written, and at the end compares them with what they should be.
static class Out {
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
