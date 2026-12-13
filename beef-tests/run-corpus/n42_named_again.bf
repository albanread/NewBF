// expect: 42
// A local with the name of another: the name means the new one until its block
// ends, and a closure keeps the one it took (the compiler warns, as upstream's
// does).
using System;
class Program {
    static int F(int a) { int a = a + 4; return a; }
    public static int Main() {
        int x = 1; delegate int() old = scope () => x;
        int x = 2; delegate int() now = scope () => x;
        String x2 = "a"; int x2 = 7;
        { int x = 5; x++; Seen.Line(x); }
        for (int i < 3) { int i = 5 + x; Seen.Line(i); if (i > 3) continue; }
        float x = 2.5f;
        Seen.Line(scope $"{x} {old()} {now()} {x2} {F(1)}");
        return Seen.Done(
            "6\n" +
            "7\n" +
            "7\n" +
            "7\n" +
            "2.5 1 2 7 5\n");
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
