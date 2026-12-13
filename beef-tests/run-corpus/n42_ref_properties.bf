// expect: 42
// N42: properties that give a ref in strings, of a ?. and as arguments;
// arguments whose type is inferred from a member, sizeof, an assignment and a
// call; a hole that names a generic type.
using System; using System.Collections;
enum Col { Red, Green, Blue }
struct In { public int v = 9; public int Run() => v; }
class Q
{
    Col mC = .Green; int m = 5; String s = "x"; float f = 1.5f; In ii = .();
    public ref Col C => ref mC;
    public ref Col FC() => ref mC;
    public ref int R => ref m;
    public ref int this[int i] => ref m;
    public ref String S => ref s;
    public ref float FF { get { return ref f; } }
    public ref In I => ref ii;
    public int Len => 7;
    public static int sAll = 3;
}
class Pair<K, V> { public static int sCount = 4; public K k; public V v; }
class Program
{
    static mixin Same(var c) { c }
    static void Gen<T>(T t) { Seen.Add(scope $"{t} "); }
    static void Generic<K, V>(K k, V v)
    {
        // A type argument's comma does not begin an alignment.
        Seen.Line(scope $"{Pair<K, V>.sCount} {Pair<K, V>.sCount,4}|{Pair<K, V>.sCount,-4}|{Pair<K, V>.sCount:X2}");
        Gen((k, v)); Gen((v, k)); let t = (k, v); Gen(t); Gen(t.0);
        Seen.Line();
    }
    public static int Main()
    {
        Q q = scope .();
        // A property that gives a `ref`, in a string, of a `?.`, and as an argument.
        Seen.Line(scope $"{q.R} {q[0]} {q.C} {q.FC()} {q.S} {q.FF} {q?.R} {q?.C} {q.I.Run()}");
        Gen(q.R); Gen(q.C); Gen(q.S); Gen(q.FF); Gen(q.I.v); Gen(-q.R); Gen(q.R > 2 ? q.R : 0); Gen(q.Len); Gen(q.Len + q.R); Gen(Q.sAll); Gen(Same!(q.C));
        Seen.Line();
        q.R++; q.R += 2; q.C = .Blue; Gen(q.R); Gen(q.C); Gen((q.R, q.C));
        Seen.Line();
        // Arguments whose type lowering does not tell by itself.
        int n = 4; float f = 2; int[] w = scope int[3]; String s = scope .("abc"); StringView v = s; List<int> l = scope .(); int? ni = 3; int[3] sz = default;
        Gen(Math.Max(n, 2)); Gen(Math.Min(f, 3)); Gen(Math.Abs(-n)); Gen(w.Count); Gen(w.IsEmpty); Gen(s.Length); Gen(v.Length); Gen(l.Count); Gen(sz.Count); Gen(ni.Value); Gen(ni.HasValue);
        Seen.Line();
        Gen(sizeof(int)); Gen(typeof(int)); Gen(nameof(n)); Gen(int32.MaxValue); Gen(default(Col)); Gen(default(int)); Gen(n++); Gen(n = 3); Gen(Math.PI_f); Gen(scope $"z{n}"); Gen(n > 1 ? "a" : "b");
        Seen.Line();
        Object o = scope box Col.Green; Gen(o); o = scope box 'h'; Gen(o); Gen(o is char8);
        Seen.Line();
        Generic(Col.Green, 'c'); Generic(1, true);
        return Seen.Done(
            "5 5 Green Green x 1.5 5 1 9\n" +
            "5 Green x 1.5 9 -5 5 7 12 3 Green \n" +
            "8 Blue (8, Blue) \n" +
            "4 2 4 3 False 3 3 0 3 3 True \n" +
            "8 int n 2147483647 Red 0 4 3 3.1415927 z3 a \n" +
            "Green h True \n" +
            "4    4|4   |04\n" +
            "(Green, c) (c, Green) (Green, c) Green \n" +
            "4    4|4   |04\n" +
            "(1, True) (True, 1) (1, True) 1 \n");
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
