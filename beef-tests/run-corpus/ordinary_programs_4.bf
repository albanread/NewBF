// expect: 0
// N40: ordinary programs: flow, constants, a parser of sums, graphs, sorts, a timer.
using System.Collections;
using System;

namespace P1
{
	class Program { static bool Parse(StringView s, out int a, out int b) { a = b = 0; int i = s.IndexOf(','); if (i == -1) return false; switch (int.Parse(s.Substring(0, i))) { case .Ok(let v): a = v; case .Err: return false; } if (int.Parse(s.Substring(i + 1)) case .Ok(out b)) return true; return false; } public static int RunAll() { if (!Parse("3,4", let a, let b)) return 1; if (Parse("3", ?, ?)) return 2; return a * 10 + b - 34; } }
}

namespace P2
{
	class Program { static int F(int n) { int r; if (n > 5) r = 1; else if (n > 3) { r = 2; } else { return 9; } return r; } static int G(int n) { var n; int r; do { r = n; if (r > 2) break; n++; } while (n < 10); return r; } static int H(int n) { String s; switch (n) { case 0: s = "a"; case 1: s = "bb"; default: return 0; } return s.Length; } static int K(bool b) { int x; if (b && F(1) == (x = 9)) return x; return 0; } public static int RunAll() => F(6) - 1 + F(4) - 2 + F(0) - 9 + G(1) - 3 + H(1) - 2 + H(0) - 1 + K(true) - 9; }
}

namespace P3
{
	class Program { static int W() { while (true) { if (Environment.TickCount != 0x7fffffff) return 5; } } static int X(int n) { for (;;) { if (n > 0) return 1; } } static int Y(int n) { if (n == 0) Runtime.FatalError("no"); else return n; } static int Z(int n) { repeat { if (n > 0) return n; } while (true); } static int V(int n) { switch (n) { case 1: return 1; default: Runtime.FatalError(); } } public static int RunAll() => W() - 5 + X(1) - 1 + Y(2) - 2 + Z(3) - 3 + V(1) - 1; }
}

namespace P4
{
	struct S { public int a; public int b; public this() { a = 1; b = 2; } public this(int n) { this = default; a = n; } public this(int x, int y) : this() { a += x; b += y; } } class Program { public static int RunAll() { S s; s.a = 4; s.b = 5; S t = .(3); S u = .(1, 1); S v = ?; v.a = 1; v.b = 1; return s.a + s.b - 9 + t.a + t.b - 3 + u.a + u.b - 5 + v.a + v.b - 2; } }
}

namespace P5
{
	class Program { const int cA = 1 << 4; const uint8 cB = 0xFF; const int32 cC = -1; const char8 cD = 'x'; const float cE = 1.5f; const String cF = "q" + "r"; const int[3] cG = .(1, 2, 3); static readonly int[] sH = new .(4, 5) ~ delete _; public static int RunAll() { int8 a = 127; int8 b = -128; uint8 c = 255; int16 d = -32768; uint16 e = 65535; int32 f = -2147483648; uint32 g = 4294967295; int64 h = 0x7FFFFFFFFFFFFFFF; uint64 i = 0xFFFFFFFFFFFFFFFF; uint8 j = cA; int8 k = cC; float l = 3; double m = 2.5f; char16 n = 'a'; char32 o = 'b'; a += 0; return (int)(a + (int)b) + 1 + c - 255 + (d < 0 ? 0 : 1) + e - 65535 + (f < 0 ? 0 : 1) + (g > 0 ? 0 : 1) + (h > 0 && i > 0 ? 0 : 1) + j - 16 + k + 1 + (int)l - 3 + (int)m - 2 + (n == 'a' && o == 'b' ? 0 : 1) + cB - 255 + (cD == 'x' ? 0 : 1) + (int)cE - 1 + cF.Length - 2 + cG[2] - 3 + sH[1] - 5; } }
}

namespace P6
{
	class Program { enum Dir { N, E, S, W; public Dir Right => (Dir)(((int)this + 1) % 4); public static Dir operator -(Dir d) => (Dir)(((int)d + 2) % 4); } [AllowDuplicates] enum Fl : uint8 { None = 0, A = 1, B = 2, AB = A | B, Al = A } public static int RunAll() { Dir d = .W; d = d.Right; Dir b = -d; Fl f = .A | .B; f &= ~.A; f |= .A; bool h = f.HasFlag(.AB); int s = 0; for (Dir x = .N; x <= .W; x++) s += (int)x; for (let v in Enum.GetValues<Dir>()) s += (int)v; return (int)d + (int)b - 2 + (h && f == .AB ? 0 : 1) + s - 12 + (.Al == Fl.A ? 0 : 1); } }
}

namespace P7
{
	class Program { static int A(char8 c) { if (c >= '0' && c <= '9') return c - '0'; let l = c | (char8)0x20; if (l >= 'a' && l <= 'f') return 10 + (l - 'a'); return -1; } static void Rot(String s) { for (int i < s.Length) { char8 c = s[i]; if (c.IsLetter) { let b = c.IsUpper ? 'A' : 'a'; s[i] = (char8)((c - b + 13) % 26 + (int)b); } } } public static int RunAll() { let s = scope String("Hello"); Rot(s); if (s != "Uryyb") return 1; Rot(s); char8 c = 'z'; c--; c += 1; char8 d = 'a' + 1; return (s == "Hello" ? 0 : 2) + A('F') - 15 + A('7') - 7 + (c == 'z' && d == 'b' ? 0 : 4); } }
}

namespace P8
{
	interface IShape { float Area { get; } String Name => "shape"; static int Count => 3; } struct Sq : IShape { float mS; public this(float s) { mS = s; } public float Area => mS * mS; } class Ci : IShape { public float mR; public float Area { get => 3 * mR * mR; } public String Name => "circle"; } class Program { static float Sum<T>(params T[] a) where T : IShape { float t = 0; for (let s in a) t += s.Area; return t; } static float One(IShape s) => s.Area; public static int RunAll() { let c = scope Ci() { mR = 2 }; IShape i = c; return (int)Sum(Sq(2), Sq(3)) - 13 + (int)One(c) - 12 + (int)One(scope box Sq(1)) - 1 + i.Name.Length - 6; } }
}

namespace P9
{
	class Par { protected int mV = 3; protected static int sS = 4; private int mP = 5; public int Pp { get => mP; protected set { mP = value; } } protected class Inn { public int mQ = 6; } protected virtual void Up(int n) { mV += n; } } class Chi : Par { Inn mI = new .() ~ delete _; protected override void Up(int n) { base.Up(n * 2); } public int Go(Chi o) { o.Up(1); Up(2); Pp = 7; delegate int() f = scope () => mV + sS; return f() + o.mV + mI.mQ + Pp; } } class Program { public static int RunAll() { return scope Chi().Go(scope Chi()) - 7 - 4 - 5 - 6 - 7; } }
}

namespace P10
{
	extension String { public int Vowels { get { int n = 0; for (let c in RawChars) if ("aeiou".Contains(c)) n++; return n; } } public void Twice() { let t = scope String(this); Append(t); } } extension List<T> { public T Last2 => this[Count - 2]; } extension Int32 { public int32 Dbl => (.)(this * 2); } static class Ex { public static int Sq(this int n) => n * n; public static bool Even(this int32 n) => n % 2 == 0; } class Program { using static Ex; public static int RunAll() { let s = scope String("audio"); s.Twice(); let l = scope List<int>() { 4, 5, 6 }; int32 k = 8; return s.Vowels - 8 + l.Last2 - 5 + (int)k.Dbl - 16 + (3).Sq() - 9 + (k.Even() ? 0 : 1); } }
}

namespace P11
{
	class Program { static (int min, int max) MinMax(Span<int> a) { (int min, int max) r = (int.MaxValue, int.MinValue); for (let v in a) { r.min = Math.Min(r.min, v); r.max = Math.Max(r.max, v); } return r; } public static int RunAll() { int[5] a = .(3, 9, 1, 7, 5); let (lo, hi) = MinMax(a); var t = MinMax(a); t.min++; (int, String) p = (1, "a"); let l = scope List<(int, String)>(); l.Add(p); l.Add((2, "b")); for (let (n, s) in l) t.max += n + s.Length; (a[0], a[1]) = (a[1], a[0]); return lo - 1 + hi - 9 + t.min - 2 + t.max - 14 + a[0] - 9 + l[1].0 - 2; } }
}

namespace P12
{
	class Tok { public enum Kind { Num, Op, LP, RP, End } public Kind mK; public float mV; public char8 mC; } class Parser { List<Tok> mT = new .() ~ DeleteContainerAndItems!(_); int mI; public Result<void> Lex(StringView s) { int i = 0; while (i < s.Length) { let c = s[i]; if (c.IsWhiteSpace) { i++; continue; } let t = new Tok(); mT.Add(t); if (c.IsDigit) { int st = i; while (i < s.Length && (s[i].IsDigit || s[i] == '.')) i++; t.mK = .Num; t.mV = Try!(float.Parse(s.Substring(st, i - st))); continue; } switch (c) { case '+', '-', '*', '/': t.mK = .Op; t.mC = c; case '(': t.mK = .LP; case ')': t.mK = .RP; default: return .Err; } i++; } mT.Add(new Tok() { mK = .End }); return .Ok; } Tok Cur => mT[mI]; float Prim() { let t = Cur; mI++; switch (t.mK) { case .Num: return t.mV; case .LP: let v = Sum(); mI++; return v; case .Op when t.mC == '-': return -Prim(); default: return 0; } } float Prod() { float v = Prim(); while (Cur.mK == .Op && (Cur.mC == '*' || Cur.mC == '/')) { let op = Cur.mC; mI++; let r = Prim(); if (op == '*') v *= r; else v /= r; } return v; } public float Sum() { var v = Prod(); while (Cur.mK == .Op && (Cur.mC == '+' || Cur.mC == '-')) { let op = Cur.mC; mI++; let r = Prod(); v = op == '+' ? v + r : v - r; } return v; } } class Program { public static int RunAll() { let p = scope Parser(); if (p.Lex("2 * (3 + 4) - -1.5 / 3") case .Err) return 1; let q = scope Parser(); if (q.Lex("2 $ 3") case .Ok) return 2; return (int)(p.Sum() * 2) - 29; } }
}

namespace P13
{
	class Matrix { public float[4][4] m; public static Matrix Id() { let r = new Matrix(); for (int i < 4) r.m[i][i] = 1; return r; } public void Mul(Matrix b, Matrix o) { for (int i < 4) for (int j < 4) { float s = 0; for (int k < 4) s += m[i][k] * b.m[k][j]; o.m[i][j] = s; } } } class Program { public static int RunAll() { let a = Matrix.Id(); defer delete a; a.m[0][3] = 5; let o = scope Matrix(); a.Mul(a, o); float[4][4] c = o.m; c[0][0] = 9; ref float[4] row = ref c[1]; row[2] = 7; return (int)o.m[0][3] - 10 + (int)o.m[0][0] - 1 + (int)c[1][2] - 7; } }
}

namespace P14
{
	class Graph { Dictionary<String, List<String>> mE = new .() ~ DeleteDictionaryAndKeysAndValues!(_); public void Edge(StringView a, StringView b) { if (mE.TryAdd(scope String(a), let k, let v)) { *k = new String(a); *v = new List<String>(); } } public int Count => mE.Count; } class Program { public static int RunAll() { let g = scope Graph(); g.Edge("a", "b"); g.Edge("a", "c"); g.Edge("b", "c"); return g.Count - 2; } }
}

namespace P15
{
	class Graph2 { Dictionary<int, List<int>> mE = new .() ~ DeleteDictionaryAndValues!(_); public void Edge(int a, int b) { if (!mE.TryGetValue(a, var l)) { l = new List<int>(); mE[a] = l; } l.Add(b); } public int Bfs(int s, int e) { let q = scope Queue<int>(); let d = scope Dictionary<int, int>(); q.Add(s); d[s] = 0; while (q.Count > 0) { let n = q.PopFront(); if (n == e) return d[n]; if (mE.GetValue(n) case .Ok(let l)) for (let m in l) if (!d.ContainsKey(m)) { d[m] = d[n] + 1; q.Add(m); } } return -1; } } class Program { public static int RunAll() { let g = scope Graph2(); g.Edge(1, 2); g.Edge(2, 3); g.Edge(1, 4); g.Edge(3, 5); return g.Bfs(1, 5) - 3 + g.Bfs(5, 1) + 1; } }
}

namespace P16
{
	class Obj { public int mRef = 1; public static int sLive; public this() { sLive++; } public ~this() { sLive--; } public void AddRef() => mRef++; public void Release() { if (--mRef == 0) delete this; } } struct Ptr<T> : IDisposable where T : Obj { public T mV; public this(T v) { mV = v; } public void Dispose() { mV?.Release(); } public static T operator ->(Self s) => s.mV; } class Program { public static int RunAll() { { using (let p = Ptr<Obj>(new Obj())) { p.mV.AddRef(); if (p->mRef != 2) return 1; p->Release(); } } return Obj.sLive; } }
}

namespace P17
{
	class Program { static int Depth(int n) { if (n == 0) return 0; return 1 + Depth(n - 1); } static void Hanoi(int n, char8 a, char8 b, char8 c, ref int moves) { if (n == 0) return; Hanoi(n - 1, a, c, b, ref moves); moves++; Hanoi(n - 1, c, b, a, ref moves); } static bool Queens(int[] col, int r, ref int cnt) { if (r == col.Count) { cnt++; return true; } bool any = false; for (int c < col.Count) { bool ok = true; for (int p < r) if (col[p] == c || Math.Abs(col[p] - c) == r - p) { ok = false; break; } if (ok) { col[r] = c; any |= Queens(col, r + 1, ref cnt); } } return any; } public static int RunAll() { int mv = 0; Hanoi(5, 'a', 'b', 'c', ref mv); int cnt = 0; let any = Queens(scope int[6], 0, ref cnt); return Depth(20) - 20 + mv - 31 + cnt - 4 + (any ? 0 : 1); } }
}

namespace P18
{
	class Program { static void Bubble<T>(T[] a) where int : operator T <=> T { for (int i < a.Count) for (int j < a.Count - 1 - i) if (a[j] > a[j + 1]) Swap!(a[j], a[j + 1]); } static int Bin<T>(T[] a, T k) where int : operator T <=> T { int lo = 0, hi = a.Count - 1; while (lo <= hi) { int m = (lo + hi) / 2; int c = a[m] <=> k; if (c == 0) return m; if (c < 0) lo = m + 1; else hi = m - 1; } return ~lo; } public static int RunAll() { let a = scope int[](5, 2, 9, 1); Bubble(a); let f = scope float[](2.5f, 1.5f); Bubble(f); let s = scope String[]("b", "a"); Bubble(s); return a[0] - 1 + a[3] - 9 + Bin(a, 5) - 2 + Bin(a, 3) + 3 + (f[0] == 1.5f ? 0 : 1) + (s[0] == "a" ? 0 : 1); } }
}

namespace P19
{
	class Set<T> where T : IHashable { HashSet<T> mS = new .() ~ delete _; public static Self operator |(Self a, Self b) { let r = new Self(); for (let v in a.mS) r.mS.Add(v); for (let v in b.mS) r.mS.Add(v); return r; } public Self Put(T v) { mS.Add(v); return this; } public int N => mS.Count; } class Program { public static int RunAll() { let a = scope Set<int>()..Put(1)..Put(2); let b = scope Set<int>(); b.Put(2).Put(3); let c = a | b; defer delete c; return c.N - 3; } }
}

namespace P20
{
	class Program { struct Rgb : this(uint8 r, uint8 g, uint8 b) { public uint32 Pack => ((uint32)r << 16) | ((uint32)g << 8) | b; public static Rgb Unpack(uint32 v) => .((uint8)(v >> 16), (uint8)(v >> 8), (uint8)v); public Rgb Mix(Rgb o, float t) { return .((uint8)(r + ((int)o.r - r) * t), (uint8)(g + ((int)o.g - g) * t), (uint8)(b + ((int)o.b - b) * t)); } } public static int RunAll() { let a = Rgb(255, 0, 16); let b = Rgb.Unpack(a.Pack); let m = Rgb(0, 100, 200).Mix(.(100, 0, 200), 0.5f); return b.r - 255 + b.g + b.b - 16 + m.r - 50 + m.g - 50 + m.b - 200 + (a == b ? 0 : 1); } }
}

namespace P21
{
	class Timer2 { public delegate void() mOn ~ delete _; public int mEvery; int mT; public this(int e, delegate void() on) { mEvery = e; mOn = on; } public void Tick() { if (++mT % mEvery == 0) mOn(); } } class App { List<Timer2> mTs = new .() ~ DeleteContainerAndItems!(_); public int mA, mB; public this() { mTs.Add(new .(2, new () => { mA++; })); mTs.Add(new .(3, new => OnB)); } void OnB() { mB += 2; } public void Run(int n) { for (int i < n) for (let t in mTs) t.Tick(); } } class Program { public static int RunAll() { let a = scope App(); a.Run(6); return a.mA - 3 + a.mB - 4; } }
}

class Program
{
	public static int Main()
	{
		if (P1.Program.RunAll() != 0) { Console.WriteLine("P1: {}", P1.Program.RunAll()); return 1; }
		if (P2.Program.RunAll() != 0) { Console.WriteLine("P2: {}", P2.Program.RunAll()); return 2; }
		if (P3.Program.RunAll() != 0) { Console.WriteLine("P3: {}", P3.Program.RunAll()); return 3; }
		if (P4.Program.RunAll() != 0) { Console.WriteLine("P4: {}", P4.Program.RunAll()); return 4; }
		if (P5.Program.RunAll() != 0) { Console.WriteLine("P5: {}", P5.Program.RunAll()); return 5; }
		if (P6.Program.RunAll() != 0) { Console.WriteLine("P6: {}", P6.Program.RunAll()); return 6; }
		if (P7.Program.RunAll() != 0) { Console.WriteLine("P7: {}", P7.Program.RunAll()); return 7; }
		if (P8.Program.RunAll() != 0) { Console.WriteLine("P8: {}", P8.Program.RunAll()); return 8; }
		if (P9.Program.RunAll() != 0) { Console.WriteLine("P9: {}", P9.Program.RunAll()); return 9; }
		if (P10.Program.RunAll() != 0) { Console.WriteLine("P10: {}", P10.Program.RunAll()); return 10; }
		if (P11.Program.RunAll() != 0) { Console.WriteLine("P11: {}", P11.Program.RunAll()); return 11; }
		if (P12.Program.RunAll() != 0) { Console.WriteLine("P12: {}", P12.Program.RunAll()); return 12; }
		if (P13.Program.RunAll() != 0) { Console.WriteLine("P13: {}", P13.Program.RunAll()); return 13; }
		if (P14.Program.RunAll() != 0) { Console.WriteLine("P14: {}", P14.Program.RunAll()); return 14; }
		if (P15.Program.RunAll() != 0) { Console.WriteLine("P15: {}", P15.Program.RunAll()); return 15; }
		if (P16.Program.RunAll() != 0) { Console.WriteLine("P16: {}", P16.Program.RunAll()); return 16; }
		if (P17.Program.RunAll() != 0) { Console.WriteLine("P17: {}", P17.Program.RunAll()); return 17; }
		if (P18.Program.RunAll() != 0) { Console.WriteLine("P18: {}", P18.Program.RunAll()); return 18; }
		if (P19.Program.RunAll() != 0) { Console.WriteLine("P19: {}", P19.Program.RunAll()); return 19; }
		if (P20.Program.RunAll() != 0) { Console.WriteLine("P20: {}", P20.Program.RunAll()); return 20; }
		if (P21.Program.RunAll() != 0) { Console.WriteLine("P21: {}", P21.Program.RunAll()); return 21; }
		return 0;
	}
}
