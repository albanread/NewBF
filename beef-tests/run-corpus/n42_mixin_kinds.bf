// expect: 42
// N42: what a mixin's argument declares; several mixins of one name; generic
// calls in generic mixins; a mixin or a block that ends with a place; a text
// for a Result<StringView>; ToScopeCStr!, ToStackString!.
using System;
using System.Collections;

class Program
{
    enum Col { Red, Green }

    class Disp : IDisposable
    {
        int mA;
        public this(int a) { mA = a; }
        public void Dispose()
        {
            Seen.Add(scope $"d{mA} ");
            delete this;
        }
    }

    // What an argument declares.
    static mixin Put(var a) { a = 123; }
    static mixin Put2(out int a) { a = 234; }
    static mixin Copy(out int a, int b) { a = b; }
    static mixin Same<T>(T b, out T a) { a = b; }
    static mixin Both(out StringView a, out int n)
    {
        a = "xyz";
        n = a.Length;
    }

    // Several of one name.
    static mixin Kind<T>(T a) where T : struct { Seen.Add("struct "); }
    static mixin Kind(Type value) { Seen.Add("type "); }
    static mixin Kind<T>(T a) where T : class, delete { Seen.Add("class "); }
    static mixin Two(int a) { 1 }
    static mixin Two(String a) { 2 }
    static mixin Two(float a) { 3 }

    class Holder<TV>
    {
        public void Tell(TV v) where TV : var
        {
            SelfOuter.Kind!(v);
        }
    }

    static void Tell<T>(T v) where T : var { Kind!(v); }

    static mixin Size<T>(T v) where T : var { 10 }
    static mixin Size<K, V>(Dictionary<K, V> value) where K : var, IHashable where V : var
    {
        int total = 0;
        if (value == null)
            total += 1;
        else
        {
            for (let (k, v) in ref value)
            {
                total += Size!(k);
                total += Size!(*v);
            }
        }
        total + 100
    }

    // Generic calls in a generic mixin.
    static void Show<T>(T t) { Seen.Add(scope $"{t} "); }
    static T Id<T>(T t) => t;
    static mixin Once<T>(T v) { Show(v); }
    static mixin Twice<T>(T v)
    {
        Once!(v);
        let l = scope List<T>();
        l.Add(Id(v));
        Show(l[0]);
        Show(l.Count == 1);
    }
    static void Through<T>(T v)
    {
        Twice!(v);
        Once!((int8)3);
    }

    // A mixin or a block that ends with a place.
    static mixin Ref(var a)
    {
        a += 1000;
        ref a
    }
    static mixin At(int[] a, int i) { ref a[i] }
    static mixin Plus(var a) { a + 1 }
    static mixin Text() { "abc" }
    static mixin Unwrap(var res) { res.Value }
    static mixin Inc(var a) { a += 5; }

    static Result<StringView> Found(int a)
    {
        if (a == 0)
            return .Err;
        return "abcd";
    }

    static int Len(Result<StringView> r) => r.Value.Length;

    static int Main()
    {
        Put!(int a);
        Put2!(var b);
        Put2!(out int c);
        Copy!(let d, a + 1);
        Same!(4.5f, var e);
        Same!("text", let f);
        Both!(let g, var h);
        Seen.Line(scope $"{a} {b} {c} {d} {e} {f.Length} {g} {h}");
        for (int i < 2)
        {
            Put2!(int n);
            Seen.Add(scope $"{n + i} ");
        }
        Seen.Line();

        Kind!(3);
        Kind!(typeof(int));
        Kind!(scope String());
        scope Holder<int>().Tell(3);
        scope Holder<String>().Tell("q");
        Tell(4);
        Tell("r");
        int t1 = Two!(3), t2 = Two!("a"), t3 = Two!(4.5f);
        Seen.Line(scope $"{t1} {t2} {t3}");

        Dictionary<int, Dictionary<int, int>> deep = scope .() { (1, null) };
        let inner = scope Dictionary<int, int>() { (2, 3) };
        Seen.Line(scope $"{Size!(deep)} {Size!(inner)} {Size!(5)}");

        Once!(Col.Green);
        Once!("s");
        Through("x");
        Through(true);
        Through(4.5f);
        Through(Col.Green);
        Through<char8>('c');
        Once!(scope int[](1));
        Seen.Line();

        int q = 4;
        int r = Ref!(q);
        Ref!(q) += 7;
        Seen.Add(scope $"{r} {q} ");
        Ref!(q) = 7;
        Ref!(q)++;
        Seen.Add(scope $"{q} ");
        Show(Ref!(Ref!(q)));
        int[] arr = scope .(1, 2);
        At!(arr, 1) = 6;
        At!(arr, 0) += At!(arr, 1);
        int* p = &At!(arr, 0);
        Inc!(*p);
        Seen.Line(scope $"{arr[0]} {arr[1]}");

        var u = { ref q };
        u = 99;
        int w = { q++; ref q };
        w++;
        Seen.Add(scope $"{q} {w} ");
        Show(Plus!(q));
        Show(Text!());
        Seen.Line();

        Result<StringView> res = "ab ";
        var cut = Unwrap!(res)..Trim();
        Seen.Add(scope $"{res.Value.Length} {cut.Length} {Found(1).Value} {Found(0) case .Err} {Len("ee")} ");
        let cstr = g.ToScopeCStr!();
        Seen.Line(scope $"{cstr[2]} {(int)cstr[3]} {ToStackString!(45)}");

        let list = new List<Disp>() { new Disp(3), new Disp(4) };
        DeleteContainerAndDisposeItems!(list);
        Seen.Line();
        return Seen.Done(
            "123 234 234 124 4.5 4 xyz 3\n" +
            "234 235 \n" +
            "struct type class struct class struct class 1 2 3\n" +
            "211 120 10\n" +
            "Green s x x True 3 True True True 3 4.5 4.5 True 3 Green Green True 3 c c True 3 int[] \n" +
            "1004 2011 1008 3008 12 6\n" +
            "100 101 101 abc \n" +
            "3 2 abcd True 2 z 0 45\n" +
            "d3 d4 \n");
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
