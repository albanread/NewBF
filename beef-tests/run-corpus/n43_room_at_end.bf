// expect: 42
// What follows a struct in a class, a struct, a tuple or a nullable lies in the
// room at that one's end, and each case of an enum has its values in the order
// of a tuple's: the sizes are upstream's, and a store of the struct leaves its
// neighbour alone.
using System; using System.Collections;
struct S { public int64 a; public int8 b; }
struct D : S { public int8 c; public int16 d; }
[CRepr] struct Empty { }
struct OverEmpty : Empty { public int8 x; public Empty e; public int8 y; }
[CRepr] struct ForC { public S s; public int8 x; }
[Reflect] class Base { public S mS; public int8 mX = 1; }
[Reflect] class Derived : Base { public S mT; public int16 mY = 2; public int8 mZ = 3; }
[Reflect] class Holder<T> { public T mA; public int8 mB; public T mC; }
enum E1 { case A(int8, int32, int8); case B(S, int8); case C(int8 x, int64 y, int16 z, int8 w); case D; }
enum E2 { case A(S, int8); case B; }
[Union] struct U { public S s; public int8 x; }
struct V { public U u; public int8 q; public (int8, int32, int8) t; public int8 r; public int16? n; public int8 r2; public S? ns; }
class Program {
    [NoInline] static void Put(ref S to, ref S from) { to = from; }
    [NoInline] static S Made(int64 a) { S s; s.a = a; s.b = (.)(a + 1); return s; }
    static void Tell(E1 e) {
        switch (e) {
            case .A(let a, let b, let c): Seen.Line(scope $"A {a} {b} {c}");
            case .B(let s, 7): Seen.Line(scope $"B {s.a} {s.b} seven");
            case .B(let s, let i): Seen.Line(scope $"B {s.a} {s.b} {i}");
            case .C(let x, let y, let z, let w): Seen.Line(scope $"C {x} {y} {z} {w}");
            case .D: Seen.Line("D");
        }
    }
    public static int Main() {
        Seen.Line(scope $"{sizeof(S)} {strideof(S)} {sizeof(D)} {sizeof(Empty)} {sizeof(OverEmpty)} {sizeof(ForC)} {offsetof(ForC, x)} {sizeof(U)}");
        Seen.Line(scope $"{typeof(Base).InstanceSize} {typeof(Derived).InstanceSize} {typeof(Holder<S>).InstanceSize} {typeof(Holder<int8>).InstanceSize}");
        Seen.Line(scope $"{sizeof((int8, int32, int8))} {sizeof((S, int8))} {sizeof(S?)} {sizeof(int16?)} {sizeof(S[2])} {sizeof(E1)} {sizeof(E2)} {sizeof(V)}");
        Seen.Line(scope $"{offsetof(V, q)} {offsetof(V, t)} {offsetof(V, r)} {offsetof(V, n)} {offsetof(V, r2)} {offsetof(V, ns)}");
        Derived d = scope .(); S s = Made(5);
        d.mS = s; d.mT = Made(7); Put(ref d.mS, ref d.mT); d.mT = default;
        Seen.Line(scope $"{d.mS.a} {d.mS.b} {d.mX} {d.mT.a} {d.mT.b} {d.mY} {d.mZ}");
        D over = default; over.c = 3; over.d = 4; Put(ref *(S*)&over, ref s); Seen.Line(scope $"{over.a} {over.b} {over.c} {over.d}");
        Tell(.A(1, 2, 3)); Tell(.B(s, 7)); Tell(.B(Made(8), 9)); Tell(.C(1, 2, 3, 4)); Tell(.D);
        E1 e = .C(5, 6, 7, 8); E1 f = e; Seen.Line(scope $"{e == f} {e == .C(5, 6, 7, 9)} {e == .D} {.D == e} {.D != e} {e}");
        if (e case .C(let x, ?, var z, 8)) { z++; Seen.Line(scope $"{x} {z}"); }
        E2 g = .A(s, 4); if (g case .A(let gs, let gi)) Seen.Line(scope $"{gs.a} {gs.b} {gi}");
        V v = default; v.u.s.b = 3; v.q = 4; v.t = (1, 2, 3); v.r = 5; v.n = 6; v.r2 = 7; v.ns = s;
        V w = v; w.u.s = Made(1); Seen.Line(scope $"{w.u.s.b} {w.q} {w.t} {w.r} {w.n} {w.r2} {w.ns.Value.b}");
        w.t = (7, 8, 9); w.n = null; w.ns = null; Seen.Line(scope $"{w.u.s.b} {w.q} {w.t} {w.r} {w.n.HasValue} {w.r2} {w.ns.HasValue}");
        List<V> l = scope .(); l.Add(v); l.Add(w); V[] all = scope V[3]; l.CopyTo(all); Seen.Line(scope $"{all[1].r2} {all[0].t} {all[0].ns.Value.b} {l[1].t}");
        delegate int() sum = scope () => v.r2 + w.t.1 + (int)d.mZ; Seen.Line(scope $"{sum()}");
        return Seen.Done(
            "9 16 12 1 3 16 9 9\n" +
            "18 33 34 11\n" +
            "6 10 10 3 32 13 11 40\n" +
            "37 28 38 34 39 16\n" +
            "7 8 1 0 0 2 3\n" +
            "5 6 3 4\n" +
            "A 1 2 3\n" +
            "B 5 6 seven\n" +
            "B 8 9 9\n" +
            "C 1 2 3 4\n" +
            "D\n" +
            "True False False False True C(5, 6, 7, 8)\n" +
            "5 8\n" +
            "5 6 4\n" +
            "2 4 (1, 2, 3) 5 6 7 6\n" +
            "2 4 (7, 8, 9) 5 False 7 False\n" +
            "7 (1, 2, 3) 6 (7, 8, 9)\n" +
            "18\n");
    }
}

/// Keeps the lines written, and at the end compares them with what they should be.
static class Seen {
    static String sText = new String() ~ delete _;
    public static void Line(StringView s) { sText.Append(s); sText.Append('\n'); }
    public static int Done(StringView want) {
        if (sText == want) return 42;
        Console.WriteLine("got:");
        Console.WriteLine(sText);
        return 1;
    }
}
