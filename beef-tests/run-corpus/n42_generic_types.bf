// expect: 42
// N42: generic classes, structs, enums, delegates, extensions and iterators,
// each with an enum, a character and a bool.
using System; using System.Collections;
enum Col { Red, Green, Blue }
interface IShow { void Show(String s); }
class Base<T> { protected T mB; public this(T b) { mB = b; } public virtual T Give() => mB; }
class Dv<T, U> : Base<T>, IShow { U mU; T[] mAr ~ delete _; public this(T t, U u) : base(t) { mU = u; mAr = new T[2](t, t); } public override T Give() => base.Give(); public void Show(String s) { s.AppendF($"{mB} {mU} {Give()} {mAr[1]} {mAr.Count}"); s.Append(" "); mU.ToString(s); s.Append(scope $"[{mAr[0]}]"); } public U this[T t] => mU; public static T sT; public static T Stat { get => sT; set { sT = value; } } }
struct Pt<T> { public T x, y; public this(T a, T b) { x = a; y = b; } public static Pt<T> operator+(Pt<T> a, Pt<T> b) => .(a.x, b.y); public override void ToString(String s) => s.AppendF("<{},{}>", x, y); }
enum Opt<T> { case None; case Some(T v); public T Or(T d) { if (this case .Some(let v)) return v; return d; } public override void ToString(String s) { switch (this) { case .None: s.Append("none"); case .Some(let v): s.AppendF($"some {v}"); } } }
delegate void Seen<T>(T t);
class Ev<T> { public Event<Seen<T>> mE ~ _.Dispose(); public void Fire(T t) { mE(t); } }
extension Dv<T, U> { public void More(String s) { s.AppendF($"{mB}/{mU}"); } }
static { public static void Ext<T>(this T t) where T : struct { Seen.Add(scope $"ext {t} "); } }
class Program {
    static void P<T>(T t) { Seen.Add(scope $"{t} "); }
    static void Multi<A, B>(A a, B b) { P(a); P(b); P((a, b)); let t = (b, a); P(t); Seen.Add(scope $"{t.0} {t.1} "); (var x, var y) = t; Seen.Add(scope $"{x} {y} "); }
    static void Ds<T, U>(T t, U u) { let d = scope Dv<T, U>(t, u); let s = scope String(); d.Show(s); Seen.Add(s); s.Clear(); d.More(s); Seen.Add(scope $" {s} {d[t]} "); Dv<T, U>.sT = t; Seen.Add(scope $"{Dv<T, U>.sT} {Dv<T, U>.Stat} "); P(d.Give()); IShow i = d; s.Clear(); i.Show(s); Seen.Add(s); Base<T> b = d; Seen.Add(scope $" {b.Give()} "); }
    static void Pts<T>(T a, T b) { var p = Pt<T>(a, b); Seen.Add(scope $"{p} {p.x} {p + p} {(p + p).x} "); P(p); P(p.y); Pt<T>[2] ps = .(p, p); Seen.Add(scope $"{ps[1].x} {ps[0]} "); let l = scope List<Pt<T>>() { p }; Seen.Add(scope $"{l[0].y} {l[0]} "); for (let q in l) Seen.Add(scope $"{q.x} "); }
    static void Os<T>(T a) { Opt<T> o = .Some(a); Seen.Add(scope $"{o} {o.Or(a)} "); if (o case .Some(let v)) { P(v); Seen.Add(scope $"{v} "); } switch (o) { case .Some(var v): Seen.Add(scope $"{v} "); case .None: } Opt<T> n = .None; Seen.Add(scope $"{n} {n.Or(a)} "); P(o); }
    static void Evs<T>(T a) { let e = scope Ev<T>(); e.mE.Add(new (t) => { Seen.Add(scope $"ev {t} "); P(t); }); e.Fire(a); }
    static void Iter<T>(IEnumerable<T> e) { for (let x in e) { Seen.Add(scope $"{x} "); P(x); } }
    static IEnumerator<T> None<T>() => null;
    static T Rec<T>(T t, int n) => n == 0 ? t : Rec(t, n - 1);
    static void Q<T>(T t) where T : IHashable { Queue<T> q = scope .(); q.Add(t); Seen.Add(scope $"{q.PopFront()} "); HashSet<T> h = scope .(); Out(t, let o); Seen.Add(scope $"{o} {Rec(t, 3)} {nameof(T)} "); T[] a = scope .(t, t); Span<T> s = a; Seen.Add(scope $"{s[1]} {s.Slice(1)[0]} "); let z = a[0]; P(z); List<T> l = scope .(a); l.Sort(scope (p1, p2) => 0); P(l[1]); Object ob = scope box t; P(ob); if (ob is T) { P((T)ob); } t.Ext(); }
    static void Out<T>(T t, out T o) { o = t; }
    static void All<T>(T t) { Multi(t, 1); Multi(t, t); Seen.Line(); Ds(t, t); Ds(1, t); Ds(t, "s"); Seen.Line(); Pts(t, t); Os(t); Evs(t); let l = scope List<T>() { t }; Iter(l); Iter<T>(l); Seen.Line(); }
    public static int Main() { All(Col.Green); Q(Col.Green); Seen.Line(); All('c'); Q('c'); Seen.Line(); All(true); Q(true); Seen.Line(); Seen.Line(); return Seen.Done(
            "Green 1 (Green, 1) (1, Green) 1 Green 1 Green Green Green (Green, Green) (Green, Green) Green Green Green Green \n" +
            "Green Green Green Green 2 Green[Green] Green/Green Green Green Green Green Green Green Green Green 2 Green[Green] Green 1 Green 1 1 2 Green[1] 1/Green Green 1 1 1 1 Green 1 1 2 Green[1] 1 Green s Green Green 2 s[Green] Green/s s Green Green Green Green s Green Green 2 s[Green] Green \n" +
            "<Green,Green> Green <Green,Green> Green <Green,Green> Green Green <Green,Green> Green <Green,Green> Green some Green Green Green Green Green none Green some Green ev Green Green Green Green Green Green \n" +
            "Green Green Green T Green Green Green Green Green Green ext Green \n" +
            "c 1 (c, 1) (1, c) 1 c 1 c c c (c, c) (c, c) c c c c \n" +
            "c c c c 2 c[c] c/c c c c c c c c c 2 c[c] c 1 c 1 1 2 c[1] 1/c c 1 1 1 1 c 1 1 2 c[1] 1 c s c c 2 s[c] c/s s c c c c s c c 2 s[c] c \n" +
            "<c,c> c <c,c> c <c,c> c c <c,c> c <c,c> c some c c c c c none c some c ev c c c c c c \n" +
            "c c c T c c c c c c ext c \n" +
            "True 1 (True, 1) (1, True) 1 True 1 True True True (True, True) (True, True) True True True True \n" +
            "True True True True 2 True[True] True/True True True True True True True True True 2 True[True] True 1 True 1 1 2 True[1] 1/True True 1 1 1 1 True 1 1 2 True[1] 1 True s True True 2 s[True] True/s s True True True True s True True 2 s[True] True \n" +
            "<True,True> True <True,True> True <True,True> True True <True,True> True <True,True> True some True True True True True none True some True ev True True True True True True \n" +
            "True True True T True True True True True True ext True \n" +
            "\n"); }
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
