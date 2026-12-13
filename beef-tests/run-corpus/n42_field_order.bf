// expect: 42
// The fields of a class or struct lie as upstream puts them, the widest first
// where that leaves no room between them, unless it says [Ordered] or [CRepr]:
// InstanceSize and sizeof, and values that go through copies, lists, boxes and
// closures.
using System; using System.Collections;
[Reflect] class B { public int8 a = 1; public int64 b = 2; public int8 c = 3; public int16 d = 4; public virtual int Sum() => a + b * 10 + c * 100 + (int)d * 1000; }
[Reflect] class C : B { public int8 e = 5; public String s = "hi"; public int8 f = 6; public bool g = true; public override int Sum() => base.Sum() + (int)e * 10000 + f * 100000 + s.Length * 1000000; }
extension B { public int8 mExt = 7; public double mD = 2.5; }
class G<T> { public int8 a = 1; public T mT; public int16 b = 2; public this(T t) { mT = t; } }
struct S { public int8 a; public int32 b; public int8 c; public int64 d; public this() { a = 1; b = 2; c = 3; d = 4; } }
struct SB : S { public int8 e; public double f; public int8 g; public this() { e = 5; f = 6.5; g = 7; } }
struct Out { public bool k; public S s; public char8 c; public SB[2] all; }
class Program {
    static S Swap(S s) { var s; s.a = (.)s.d; s.d = s.b; return s; }
    static int Take(SB s, S* p, ref S r) { p.b += 5; r.c++; return s.a + s.b + s.c + s.d + s.e + (int)s.f + s.g; }
    public static int Main() {
        C c = scope C(); B b = new C(); defer delete b;
        Seen.Line(scope $"{c.Sum()} {b.Sum()} {c.mExt} {c.mD} {c.g}");
        for (let f in typeof(C).GetFields()) Seen.Add(scope $"{f.Name} "); Seen.Line();
        Seen.Line(scope $"{typeof(B).InstanceSize} {typeof(C).InstanceSize} {sizeof(S)} {strideof(S)} {sizeof(SB)} {sizeof(Out)} {alignof(Out)}");
        G<int8> g = scope .(9); G<S> h = scope .(.()); G<String> k = scope .("xyz");
        Seen.Line(scope $"{g.a}{g.mT}{g.b} {h.a}{h.mT.d}{h.b} {k.a}{k.mT}{k.b} {sizeof(decltype(h.mT))}");
        S s = .(); S t = Swap(s); Seen.Line(scope $"{t.a} {t.b} {t.c} {t.d} {s.a} {s.d}");
        SB x = .(); Seen.Line(scope $"{Take(x, &s, ref t)} {s.b} {t.c} {(x.e)} {x.f} {x.g}");
        Out o = default; o.k = true; o.c = 'q'; o.all[1] = x; o.s = s; o.all[0].f = 1.5;
        Out[3] many = default; many[2] = o; Out q = many[2];
        Seen.Line(scope $"{q.k} {q.c} {q.all[1].f} {q.all[1].g} {q.all[0].f} {q.s.b} {q.s.d}");
        List<SB> l = scope .(); for (int i < 5) { x.f += i; l.Add(x); } Seen.Line(scope $"{l[4].f} {l[1].f} {l[3].a}");
        Dictionary<int8, S> d = scope .(); d[3] = s; d[4] = t; Seen.Line(scope $"{d[3].b} {d[4].b} {d[4].d}");
        S cmp = s; Seen.Line(scope $"{cmp == s} {cmp == t}"); Object ob = scope box s; Seen.Line(scope $"{((S)ob).b}");
        delegate int() fl = scope () => x.g + s.b; Seen.Line(fl());
        return Seen.Done(
            "2654321 2654321 7 2.5 True\n" +
            "e s f g a b c d mExt mD \n" +
            "29 40 14 16 24 66 8\n" +
            "192 142 1xyz2 14\n" +
            "4 2 3 2 1 4\n" +
            "28 7 4 5 6.5 7\n" +
            "True q 6.5 7 1.5 7 4\n" +
            "16.5 7.5 1\n" +
            "7 2 2\n" +
            "True False\n" +
            "7\n" +
            "14\n");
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
