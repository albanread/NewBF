// expect: 42
// The environment's variables (N42).
using System;
using System.Collections;
class Program {
    static int Main() {
        let v = scope String();
        { let t__ = Environment.GetEnvironmentVariable("NBF_NONE", v) case .Err; Seen.Line(scope $"{t__}"); };
        Environment.SetEnvironmentVariable("NBF_ONE", "a b=c");
        Environment.SetEnvironmentVariable("NBF_TWO", "");
        Environment.GetEnvironmentVariable("NBF_ONE", v);
        Seen.Line(v);
        v.Append('+');
        { let t__ = Environment.GetEnvironmentVariable("NBF_TWO", v) case .Ok; Seen.Line(scope $"{t__}"); };
        Seen.Line(v);
        { let t__ = Environment.SetEnvironmentVariable("A=B", "x") case .Err; Seen.Line(scope $"{t__}"); };
        { let t__ = Environment.SetEnvironmentVariable("", "x") case .Err; Seen.Line(scope $"{t__}"); };
        let all = scope Dictionary<String, String>();
        defer { for (let kv in all) { delete kv.key; delete kv.value; } }
        Environment.GetEnvironmentVariables(all);
        { let t__ = all["NBF_ONE"]; Seen.Line(scope $"{t__}"); };
        { let t__ = all["NBF_TWO"].Length; Seen.Line(scope $"{t__}"); };
        let n = all.Count;
        Environment.SetEnvironmentVariable(all, "NBF_ONE", "new");
        Environment.SetEnvironmentVariable(all, "NBF_THREE", "3");
        Seen.Line(scope $"{all["NBF_ONE"]} {all["NBF_THREE"]} {all.Count - n}");
        v.Clear();
        Environment.GetEnvironmentVariable("NBF_ONE", v);
        Seen.Line(v);
        return Seen.Done(
            "True\n" +
            "a b=c\n" +
            "True\n" +
            "a b=c+\n" +
            "True\n" +
            "True\n" +
            "a b=c\n" +
            "0\n" +
            "new 3 1\n" +
            "a b=c\n");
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
