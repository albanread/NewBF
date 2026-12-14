// expect: 42
// What reflection calls a member that an extension hides, an overload for a
// lambda and the field of a property, and the order of fields: the type's own,
// then its base's.
using System; using System.Reflection;
[Reflect] class A { public int M() => 1; public int P { get; set; } public int mB = 1; public static int F(delegate int(int) f) => f(1); public static int F(delegate int(String) f) => f("a"); public virtual void V() { } }
extension A { public new int M() => 2; public new int P { get => 5; set { } } public int W() => base.M(); }
interface IM { int M(); }
[Reflect] class B : A, IM { public new int M() => 3; public new int mB = 4; public override void V() { } }
class Program {
    static int Go<T>(T t) where T : A => t.M() + t.mB;
    static void Who(String s = Compiler.CallerMemberName) { Seen.Line(s); }
    static void Twice(int a) { Who(); }
    static void Twice<T>(T a) where T : class { Who(); }
    static void Twice<T>(T a) where T : struct { Who(); }
    public static int Main() {
        for (let m in typeof(A).GetMethods()) Seen.Add(scope $"{m.Name} "); Seen.Line();
        for (let m in typeof(B).GetMethods()) Seen.Add(scope $"{m.Name} "); Seen.Line();
        for (let m in typeof(B).GetFields()) Seen.Add(scope $"{m.Name} "); Seen.Line();
        B b = scope B(); Seen.Line(scope $"{b.M()} {Go(b)} {b.W()} {nameof(A.M)} {typeof(B)}");
        Seen.Line(scope $"{A.F(scope (x) => x + 1)} {A.F(scope (x) => x.Length)}");
        Twice("s"); Twice(1.5f); Twice(1);
        return Seen.Done(
            "F F M M V W get_P get_P set_P set_P \n" +
            "M V F F M M V W get_P get_P set_P set_P \n" +
            "mB mB prop__P \n" +
            "3 3 1 M B\n" +
            "2 1\n" +
            "Twice\n" +
            "Twice\n" +
            "Twice\n");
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
