// expect: 42
// N42: the cases of an enum given to a params list.
using System;
enum Col { Red, Green, Blue }
class Program {
 static void All(params Col[] c) { for (let x in c) Seen.Add(scope $"{x} "); }
 static void Sp(params Span<Col> c) { for (let x in c) Seen.Add(scope $"{x} "); }
 public static int Main() { Col a = .Green; All(.Green, a); Sp(.Red, .Blue); All(.Blue); Seen.Line(); return Seen.Done(
            "Green Green Red Blue Blue \n"); } }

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
