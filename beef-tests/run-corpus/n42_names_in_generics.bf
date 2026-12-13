// expect: 42
// N42: what an enum, a character, a number and a bool are called in every kind
// of generic code.
using System; using System.Collections;
enum Col { Red, Green, Blue }
enum Big : uint8 { One = 1, Two = 200 }
enum Sh { case Dot; case Circle(Col c, char8 ch); }
struct Pt<T> { public T x; public this(T v) { x = v; } public override void ToString(String s) { s.AppendF($"<{x}>"); } }
class Holder<T> { public T mV; public T Prop { get => mV; set { mV = value; } } public T[2] mA; public T* Ptr() => &mV; public this(T v) { mV = v; mA[1] = v; }
    public void Show(String s) { s.AppendF($"{mV},{Prop},{mA[1]},{*Ptr()}"); }
    public T this[int i] => mA[i];
    public Result<T> Try() => .Ok(mV); public T? Maybe() => mV; public (T a, int n) Tup() => (mV, 1); }
class Derived<T> : Holder<T> { public this(T v) : base(v) { } public void Show2(String s) { s.AppendF($"{mV} {base.mV} {this[1]}"); } }
class Program {
    static void P<T>(T v) { Seen.Add(scope $"{v} "); }
    static void Q<T>(T v) { P(v); P<T>(v); T w = v; Seen.Add(scope $"{w} "); w.ToString(scope String()); String s = scope .(); w.ToString(s); Seen.Add(s); Seen.Add(" "); }
    static void R<T>(T v) { Object o = scope box v; Seen.Add(scope $"{o} {o} {typeof(T)} "); }
    static void L<T>(T v) { List<T> l = scope .() { v, v }; for (let x in l) Seen.Add(scope $"{x} "); Seen.Add(scope $"{l[0]} {l.Back} "); for (var x in ref l) Seen.Add(scope $"{x} "); }
    static void D<T>(T v) where T : IHashable { Dictionary<T, T> d = scope .(); d[v] = v; for (let kv in d) Seen.Add(scope $"{kv.key}={kv.value} "); for (let (k, x) in d) Seen.Add(scope $"{k}={x} "); if (d.TryGetValue(v, let q)) Seen.Add(scope $"{q} "); for (let k in d.Keys) Seen.Add(scope $"{k} "); for (let k in d.Values) Seen.Add(scope $"{k} "); }
    static void H<T>(T v) { Holder<T> h = scope .(v); String s = scope .(); h.Show(s); Seen.Add(s); Seen.Add(scope $" {h.mV} {h.Prop} {h.mA[1]} {h[1]} {h.Try().Value} {h.Maybe().Value} {h.Tup().a} {h.Tup().0} ");
        if (h.Try() case .Ok(let x)) Seen.Add(scope $"{x} "); if (h.Maybe() case let y) Seen.Add(scope $"{y} "); let (a, n) = h.Tup(); Seen.Add(scope $"{a} "); var t = h.Tup(); Seen.Add(scope $"{t} {h.Maybe()} ");
        Derived<T> d = scope .(v); s.Clear(); d.Show2(s); Seen.Add(s); Seen.Add(" "); }
    static void F<T>(T v) { delegate T() f = scope () => v; Seen.Add(scope $"{f()} "); delegate void(T) g = scope (x) => { Seen.Add(scope $"{x} "); }; g(v); function T(T) k = (x) => x; Seen.Add(scope $"{k(v)} "); }
    static void A<T>(T v) { T[] a = scope T[2](v, v); for (let x in a) Seen.Add(scope $"{x} "); T[3] b = .(v, v, v); for (let x in b) Seen.Add(scope $"{x} "); Seen.Add(scope $"{b[1]} {a[1]} "); Span<T> s = a; for (let x in s) Seen.Add(scope $"{x} "); Seen.Add(scope $"{s[0]} "); T* p = &b[0]; Seen.Add(scope $"{*p} {p[1]} {*(p+1)} "); ref T r = ref b[2]; Seen.Add(scope $"{r} "); }
    static void V<T>(params T[] v) { for (let x in v) Seen.Add(scope $"{x} "); Seen.Add(StringView(scope String()..AppendF("{}", v[0]))); Seen.Add(" "); }
    static void C<T>(T v, bool b) { Seen.Add(scope $"{b ? v : default} {v ?? v} "); }
    static void C2<T>(T v, bool b) { Seen.Add(scope $"{b ? v : default} "); var z = b ? v : default(T); Seen.Add(scope $"{z} "); T m = default; m = v; Seen.Add(scope $"{m} {Id(v)} {Id<T>(v)} {Pt<T>(v)} {Pt<T>(v).x} "); Out(let o, v); Seen.Add(scope $"{o} "); switch (v) { default: Seen.Add(scope $"{v} "); } }
    static T Id<T>(T v) => v;
    static void Out<T>(out T o, T v) { o = v; }
    static mixin M<T>(T v) { Seen.Add(scope $"{v} "); v }
    static void X<T>(T v) { let q = M!(v); Seen.Add(scope $"{q} {M!<T>(v)} "); void Loc(T z) { Seen.Add(scope $"{z} {v} "); } Loc(v); void Loc2<U>(U z) { Seen.Add(scope $"{z} "); } Loc2(v); }
    static void All<T>(T v) where T : IHashable { P(v); Q(v); R(v); Seen.Line(); L(v); D(v); Seen.Line(); H(v); Seen.Line(); F(v); A(v); V(v); V<T>(v, v); Seen.Line(); C2(v, true); X(v); Seen.Line(); Seen.Line(); }
    public static int Main() {
        All(Col.Green); All(Big.Two); All('x'); All((int8)-3); All(true); All('\u{7e}'); All((char16)'y'); All((uint16)65535); All(1.5f); All((uint32)4000000000); All((uint64)18446744073709551615);
        Sh s = .Circle(.Blue, 'c'); P(s); Seen.Line();
        Seen.Line(); return Seen.Done(
            "Green Green Green Green Green Green Green Col \n" +
            "Green Green Green Green Green Green Green=Green Green=Green Green Green Green \n" +
            "Green,Green,Green,Green Green Green Green Green Green Green Green Green Green Green Green (Green, 1) Green Green Green Green \n" +
            "Green Green Green Green Green Green Green Green Green Green Green Green Green Green Green Green Green Green Green Green Green Green \n" +
            "Green Green Green Green Green <Green> Green Green Green Green Green Green Green Green Green Green \n" +
            "\n" +
            "Two Two Two Two Two Two Two Big \n" +
            "Two Two Two Two Two Two Two=Two Two=Two Two Two Two \n" +
            "Two,Two,Two,Two Two Two Two Two Two Two Two Two Two Two Two (Two, 1) Two Two Two Two \n" +
            "Two Two Two Two Two Two Two Two Two Two Two Two Two Two Two Two Two Two Two Two Two Two \n" +
            "Two Two Two Two Two <Two> Two Two Two Two Two Two Two Two Two Two \n" +
            "\n" +
            "x x x x x x x char8 \n" +
            "x x x x x x x=x x=x x x x \n" +
            "x,x,x,x x x x x x x x x x x x (x, 1) x x x x \n" +
            "x x x x x x x x x x x x x x x x x x x x x x \n" +
            "x x x x x <x> x x x x x x x x x x \n" +
            "\n" +
            "-3 -3 -3 -3 -3 -3 -3 int8 \n" +
            "-3 -3 -3 -3 -3 -3 -3=-3 -3=-3 -3 -3 -3 \n" +
            "-3,-3,-3,-3 -3 -3 -3 -3 -3 -3 -3 -3 -3 -3 -3 (-3, 1) -3 -3 -3 -3 \n" +
            "-3 -3 -3 -3 -3 -3 -3 -3 -3 -3 -3 -3 -3 -3 -3 -3 -3 -3 -3 -3 -3 -3 \n" +
            "-3 -3 -3 -3 -3 <-3> -3 -3 -3 -3 -3 -3 -3 -3 -3 -3 \n" +
            "\n" +
            "True True True True True True True bool \n" +
            "True True True True True True True=True True=True True True True \n" +
            "True,True,True,True True True True True True True True True True True True (True, 1) True True True True \n" +
            "True True True True True True True True True True True True True True True True True True True True True True \n" +
            "True True True True True <True> True True True True True True True True True True \n" +
            "\n" +
            "~ ~ ~ ~ ~ ~ ~ char8 \n" +
            "~ ~ ~ ~ ~ ~ ~=~ ~=~ ~ ~ ~ \n" +
            "~,~,~,~ ~ ~ ~ ~ ~ ~ ~ ~ ~ ~ ~ (~, 1) ~ ~ ~ ~ \n" +
            "~ ~ ~ ~ ~ ~ ~ ~ ~ ~ ~ ~ ~ ~ ~ ~ ~ ~ ~ ~ ~ ~ \n" +
            "~ ~ ~ ~ ~ <~> ~ ~ ~ ~ ~ ~ ~ ~ ~ ~ \n" +
            "\n" +
            "y y y y y y y char16 \n" +
            "y y y y y y y=y y=y y y y \n" +
            "y,y,y,y y y y y y y y y y y y (y, 1) y y y y \n" +
            "y y y y y y y y y y y y y y y y y y y y y y \n" +
            "y y y y y <y> y y y y y y y y y y \n" +
            "\n" +
            "65535 65535 65535 65535 65535 65535 65535 uint16 \n" +
            "65535 65535 65535 65535 65535 65535 65535=65535 65535=65535 65535 65535 65535 \n" +
            "65535,65535,65535,65535 65535 65535 65535 65535 65535 65535 65535 65535 65535 65535 65535 (65535, 1) 65535 65535 65535 65535 \n" +
            "65535 65535 65535 65535 65535 65535 65535 65535 65535 65535 65535 65535 65535 65535 65535 65535 65535 65535 65535 65535 65535 65535 \n" +
            "65535 65535 65535 65535 65535 <65535> 65535 65535 65535 65535 65535 65535 65535 65535 65535 65535 \n" +
            "\n" +
            "1.5 1.5 1.5 1.5 1.5 1.5 1.5 float \n" +
            "1.5 1.5 1.5 1.5 1.5 1.5 1.5=1.5 1.5=1.5 1.5 1.5 1.5 \n" +
            "1.5,1.5,1.5,1.5 1.5 1.5 1.5 1.5 1.5 1.5 1.5 1.5 1.5 1.5 1.5 (1.5, 1) 1.5 1.5 1.5 1.5 \n" +
            "1.5 1.5 1.5 1.5 1.5 1.5 1.5 1.5 1.5 1.5 1.5 1.5 1.5 1.5 1.5 1.5 1.5 1.5 1.5 1.5 1.5 1.5 \n" +
            "1.5 1.5 1.5 1.5 1.5 <1.5> 1.5 1.5 1.5 1.5 1.5 1.5 1.5 1.5 1.5 1.5 \n" +
            "\n" +
            "4000000000 4000000000 4000000000 4000000000 4000000000 4000000000 4000000000 uint32 \n" +
            "4000000000 4000000000 4000000000 4000000000 4000000000 4000000000 4000000000=4000000000 4000000000=4000000000 4000000000 4000000000 4000000000 \n" +
            "4000000000,4000000000,4000000000,4000000000 4000000000 4000000000 4000000000 4000000000 4000000000 4000000000 4000000000 4000000000 4000000000 4000000000 4000000000 (4000000000, 1) 4000000000 4000000000 4000000000 4000000000 \n" +
            "4000000000 4000000000 4000000000 4000000000 4000000000 4000000000 4000000000 4000000000 4000000000 4000000000 4000000000 4000000000 4000000000 4000000000 4000000000 4000000000 4000000000 4000000000 4000000000 4000000000 4000000000 4000000000 \n" +
            "4000000000 4000000000 4000000000 4000000000 4000000000 <4000000000> 4000000000 4000000000 4000000000 4000000000 4000000000 4000000000 4000000000 4000000000 4000000000 4000000000 \n" +
            "\n" +
            "18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 uint64 \n" +
            "18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615=18446744073709551615 18446744073709551615=18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 \n" +
            "18446744073709551615,18446744073709551615,18446744073709551615,18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 (18446744073709551615, 1) 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 \n" +
            "18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 \n" +
            "18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 <18446744073709551615> 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 18446744073709551615 \n" +
            "\n" +
            "Circle(Blue, c) \n" +
            "\n");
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
