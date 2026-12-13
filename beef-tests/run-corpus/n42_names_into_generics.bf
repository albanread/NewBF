// expect: 42
// N42: the same, given to a generic method by every kind of expression.
using System; using System.Collections;
enum Col { Red, Green, Blue }
class K { public Col mC = .Green; public char8 mH = 'h'; public Col P => mC; public ref Col R => ref mC; public Col* Q() => &mC; public Col[] mA = new .(.Green, .Blue) ~ delete _; public List<Col> mL = new .() { .Green } ~ delete _; public Dictionary<Col, char8> mD = new .() ~ delete _; public (Col c, char8 h) T() => (mC, mH); public Col? N() => mC; public Result<Col> E() => mC; public delegate Col(Col) mF = new (x) => x ~ delete _; public Col[2] mS = .(.Green, .Green); public static Col sC = .Green; public Span<Col> S() => mA; }
class Program {
    static void Out(out Col c, out char8 h) { c = .Green; h = 'h'; }
    static void Ref(ref Col c) { c = .Green; }
    static void Obj(Object o) { Seen.Add(scope $"{o} "); }
    static void Objs(params Object[] o) { for (let x in o) Seen.Add(scope $"{x} "); }
    static void Gen<T>(T t) { Seen.Add(scope $"{t} "); }
    static T Id<T>(T t) => t;
    static mixin Mx(Col c) { c }
    static mixin My<T>(T c) { Seen.Add(scope $"{c} "); c }
    static void Opt(Col c = .Green, char8 h = 'h') { Seen.Add(scope $"{c} {h} "); }
    static void All(params Col[] c) { for (let x in c) Seen.Add(scope $"{x} "); for (int i < c.Count) Seen.Add(scope $"{c[i]} "); }
    static void Loop(Span<char8> s) { for (let c in s) { Seen.Add(scope $"{c} "); Gen(c); } for (let c in "ab".RawChars) Gen(c); for (let c in "ab".DecodedChars) Gen(c); Gen("xy"[1]); }
    public static int Main() {
        K k = scope .(); k.mD[.Green] = 'h';
        Seen.Line(scope $"{k.mC} {k.mH} {k.P} {k.R} {*k.Q()} {k.mA[0]} {k.mL[0]} {k.mD[.Green]} {k.T().c} {k.T().0} {k.T().h} {k.N().Value} {k.N()} {k.E().Value} {k.mF(.Green)} {k.mS[1]} {K.sC} {k.S()[0]} {k?.mC}");
        Gen(k.mC); Gen(k.mH); Gen(k.P); Gen(k.R); Gen(*k.Q()); Gen(k.mA[0]); Gen(k.mL[0]); Gen(k.mD[.Green]); Gen(k.T().c); Gen(k.T().0); Gen(k.T().h); Gen(k.N().Value); Gen(k.N()); Gen(k.E().Value); Gen(k.mF(.Green)); Gen(k.mS[1]); Gen(K.sC); Gen(k.S()[0]); Gen(k.mL.Back); Gen(k.mL.Front); Seen.Line();
        Objs(k.mC, k.mH, k.P, k.R, *k.Q(), k.mA[0], k.mL[0], k.mD[.Green], k.T().c, k.T().0, k.T().h, k.N().Value, k.E().Value, k.mF(.Green), k.mS[1], K.sC, k.S()[0]); Seen.Line();
        Out(let a, let b); Gen(a); Gen(b); Seen.Add(scope $"{a} {b} "); Out(var c, var d); Gen(c); Obj(scope box d); Col e = .Red; Ref(ref e); Gen(e); Seen.Add(scope $"{e} ");
        for (let x in k.mA) { Gen(x); Seen.Add(scope $"{x} "); } for (let x in k.mL) Gen(x); for (var x in ref k.mA) { Gen(x); Seen.Add(scope $"{x} "); } for (let (x, y) in k.mD) { Gen(x); Gen(y); } for (let kv in k.mD) { Gen(kv.key); Gen(kv.value); } Seen.Line();
        let (p, q) = k.T(); Gen(p); Gen(q); Seen.Add(scope $"{p} {q} "); if (k.mD.TryGetValue(.Green, let z)) { Gen(z); Seen.Add(scope $"{z} "); } if (k.N() case let w) { Gen(w); Seen.Add(scope $"{w} "); } if (k.E() case .Ok(let v)) { Gen(v); Seen.Add(scope $"{v} "); } for (let x in k.mD.Keys) { Gen(x); Seen.Add(scope $"{x} "); } for (let x in k.mD.Values) { Gen(x); Seen.Add(scope $"{x} "); } Seen.Line();
        Gen(Id(k.mC)); Gen(Id(Id(k.mA[0]))); Seen.Add(scope $"{Id(k.mL[0])} "); Gen(Mx!(k.mC)); Gen(My!(k.mH)); Seen.Add(scope $"{My!(k.mC)} "); Opt(); All(.Green, k.mC); Loop(Span<char8>("ab".Ptr, 2)); Seen.Line();
        var t = (k.mC, k.mH, 3); Gen(t); Gen(t.0); Seen.Add(scope $"{t} {t.1} "); bool f = a == .Green; Gen(f ? a : .Red); Seen.Add(scope $"{f ? k.mC : .Red} {a | .Blue} "); Gen(a | .Blue); Col? n = null; Gen(n ?? .Green); Seen.Add(scope $"{n ?? .Green} {n} "); n = .Green; Gen(n); Gen(n.Value); Gen(n.GetValueOrDefault()); Seen.Line();
        delegate void(Col, char8) g = scope (x, y) => { Gen(x); Gen(y); Seen.Add(scope $"{x} {y} {a} "); Gen(a); }; g(.Green, 'h'); g(k.mC, k.mH); void Loc(Col x, char8 y) { Gen(x); Gen(y); Gen(b); Seen.Add(scope $"{x} {y} {b} "); } Loc(.Green, 'h'); Seen.Line();
        Object o = scope box k.mC; Gen(o); Seen.Add(scope $"{o is Col} {(Col)o} "); Gen((Col)o); if (let cc = o as Col?) Gen(cc);  String s = scope .(); s.AppendF("{} {} {0}", k.mC, k.mL[0]); s.Append(k.mH); k.mA[0].ToString(s); Seen.Add(s); Seen.Line();
        switch (k.mC) { case let sw: Gen(sw); Seen.Add(scope $"{sw} "); } Col[,] m2 = scope Col[1, 1]; m2[0, 0] = .Green; Gen(m2[0, 0]); Seen.Add(scope $"{m2[0, 0]} "); List<List<Col>> ll = scope .() { k.mL }; Gen(ll[0][0]); Seen.Add(scope $"{ll[0][0]} "); for (let x in ll) for (let y in x) { Gen(y); Seen.Add(scope $"{y} "); } let arr = scope Col[](.Green); Gen(arr[0]); Seen.Add(scope $"{arr[0]} "); char8 up = 'a'; Gen(up.ToUpper); Gen((char8)(up + 1)); Gen(up + 1); up++; Gen(up); Gen(up++); Seen.Line();
        Seen.Line(); return Seen.Done(
            "Green h Green Green Green Green Green h Green Green h Green Green Green Green Green Green Green Green\n" +
            "Green h Green Green Green Green Green h Green Green h Green Green Green Green Green Green Green Green Green \n" +
            "Green h Green Green Green Green Green h Green Green h Green Green Green Green Green Green \n" +
            "Green h Green h Green h Green Green Green Green Blue Blue Green Green Green Blue Blue Green h Green h \n" +
            "Green h Green h h h Green Green Green Green Green Green h h \n" +
            "Green Green Green Green h h Green Green Green h Green Green Green Green a a b b a b a b y \n" +
            "(Green, h, 3) Green (Green, h, 3) h Green Green 3 3 Green Green null Green Green Green \n" +
            "Green h Green h Green Green Green h Green h Green Green Green h h Green h h \n" +
            "Green True Green Green Green Green Green GreenhGreen\n" +
            "Green Green Green Green Green Green Green Green Green Green A b b b b \n" +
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
