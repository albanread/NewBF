// expect: 42
// N42: generic methods of one name that differ in what they ask of T: F<T>(T),
// F<T>(T[]), F<T>(T*), F<T>(List<T>), F<T>(T?): the closest one is called (the
// first was).
using System;
using System.Collections;

class Program
{
    static int Ref<T>(ref T[] x) => 1;
    static int Ref<T>(ref T[][] x) => 2;
    static int Deep<T>(T[] x) => 1;
    static int Deep<T>(T[][] x) => 2;

    static String Of<T>(T x) => "one";
    static String Of<T>(T[] x) => "array";
    static String Of<T>(T* x) => "pointer";
    static String Of<T>(List<T> x) => "list";
    static String Of<T>(List<List<T>> x) => "lists";

    static int May<T>(T? x) where T : struct => 1;
    static int May<T>(T x) => 0;

    static int Two<T>(T a, int b) => 1;
    static int Two<T>(int a, T b) => 2;
    static int Two<T>(T a, String b) => 3;

    static void All<T>(T v)
    {
        let l = scope List<T>();
        l.Add(v);
        Seen.Add(scope $"{Of(v)} {Of(scope T[](v))} {Of(l)} {May(v)}; ");
    }

    struct Text
    {
        String mTo;
        public this(String to) { mTo = to; }
        public void Put<T>(T v) => mTo.AppendF("{},", v);
        public void Put<T>(Span<T> v)
        {
            mTo.Append("[");
            for (let x in v)
                Put(x);
            mTo.Append("]");
        }
    }

    static int Main()
    {
        int[][] deep = scope int[1][];
        int[] flat = scope int[](4);
        deep[0] = flat;
        Seen.Line(scope $"{Ref(ref deep)} {Ref(ref flat)} {Deep(deep)} {Deep(deep[0])}");
        int q = 1;
        int? n = 3;
        let l = scope List<int>();
        let ll = scope List<List<int>>();
        Seen.Line(scope $"{Of(q)} {Of(&q)} {Of(flat)} {Of(l)} {Of(ll)} {Of("a")} {Of<int>(flat)}");
        Seen.Line(scope $"{May(n)} {May(3)} {Two("a", 3)} {Two(3, 4.5f)} {Two(3.5f, "q")}");
        All(3);
        All("a");
        All('c');
        Seen.Line();
        let s = scope String();
        let t = Text(s);
        t.Put(4);
        t.Put((Span<int>)scope int[](1, 2));
        t.Put("x");
        Seen.Line(s);
        return Seen.Done(
            "2 1 2 1\n" +
            "one pointer array list lists one array\n" +
            "1 0 1 2 3\n" +
            "one array list 0; one array list 0; one array list 0; \n" +
            "4,[1,2,]x,\n");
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
