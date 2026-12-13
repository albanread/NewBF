// expect: 0
// N40: ordinary programs: shapes, a parser, a matrix, words counted.
using System.Collections;
using System;

namespace P1
{
	abstract class Shape { public abstract float Area { get; } public virtual String Name => "shape"; public override void ToString(String s) { s.AppendF("{}:{:0.0}", Name, Area); } } class Sq : Shape { float mS; public this(float s) { mS = s; } public override float Area => mS * mS; public override String Name => "sq"; } class Ci : Shape { float mR; public this(float r) { mR = r; } public override float Area { get { return 3 * mR * mR; } } } class Program { public static int RunAll() { let l = scope List<Shape>(); defer ClearAndDeleteItems!(l); l.Add(new Sq(2)); l.Add(new Ci(1)); let s = scope String(); for (let x in l) { if (@x.Index > 0) s.Append(", "); x.ToString(s); } return s == "sq:4.0, shape:3.0" ? 0 : 1; } }
}

namespace P2
{
	class Node<T> { public T mV; public Node<T> mNext ~ delete _; } class Stack2<T> { Node<T> mHead ~ delete _; public int Count { get; private set; } public void Push(T v) { let n = new Node<T>(); n.mV = v; n.mNext = mHead; mHead = n; Count++; } public Result<T> Pop() { if (mHead == null) return .Err; let n = mHead; mHead = n.mNext; n.mNext = null; let v = n.mV; delete n; Count--; return v; } } class Program { public static int RunAll() { let s = scope Stack2<int>(); for (int i < 5) s.Push(i * i); int t = 0; while (s.Pop() case .Ok(let v)) t += v; return t - 30 + s.Count; } }
}

namespace P3
{
	enum Tok { case Num(double v); case Op(char8 c); case End; } class Lexer { String mS; int mI; public this(String s) { mS = s; } public Tok Next() { while (mI < mS.Length && mS[mI].IsWhiteSpace) mI++; if (mI >= mS.Length) return .End; let c = mS[mI]; if (c.IsDigit) { int st = mI; while (mI < mS.Length && (mS[mI].IsDigit || mS[mI] == '.')) mI++; return .Num(double.Parse(StringView(mS, st, mI - st)).Value); } mI++; return .Op(c); } } class Parser { Lexer mL; Tok mT; public this(Lexer l) { mL = l; mT = l.Next(); } void Adv() { mT = mL.Next(); } public double Expr() { double v = Term(); while (true) { switch (mT) { case .Op('+'): Adv(); v += Term(); case .Op('-'): Adv(); v -= Term(); default: return v; } } } double Term() { double v = Fact(); while (true) { if (mT case .Op(let c)) { if (c == '*') { Adv(); v *= Fact(); continue; } else if (c == '/') { Adv(); v /= Fact(); continue; } } return v; } } double Fact() { switch (mT) { case .Num(let v): Adv(); return v; case .Op('('): Adv(); let v = Expr(); Adv(); return v; case .Op('-'): Adv(); return -Fact(); default: return 0; } } } class Program { public static int RunAll() { let p = scope Parser(scope Lexer("2 * (3 + 4.5) - 10 / 4")); return (int)((p.Expr() - 12.5) * 100); } }
}

namespace P4
{
	struct Vec3 : IHashable { public float x, y, z; public this(float x, float y, float z) { this.x = x; this.y = y; this.z = z; } public static Vec3 operator +(Vec3 a, Vec3 b) => .(a.x + b.x, a.y + b.y, a.z + b.z); public static Vec3 operator *(Vec3 a, float f) => .(a.x * f, a.y * f, a.z * f); public static bool operator ==(Vec3 a, Vec3 b) => a.x == b.x && a.y == b.y && a.z == b.z; public float Length => Math.Sqrt(x * x + y * y + z * z); public int GetHashCode() => (int)x ^ (int)y; public Vec3 Norm() { let l = Length; return l == 0 ? .(0, 0, 0) : this * (1 / l); } public static readonly Vec3 Zero = .(0, 0, 0); } class Program { public static int RunAll() { Vec3 a = .(3, 4, 0); var b = a + Vec3(0, 0, 0) * 2; b += a; if (!(b == .(6, 8, 0))) return 1; let d = scope Dictionary<Vec3, int>(); d[a] = 3; d[b] = 4; if (d[.(3, 4, 0)] != 3) return 2; return (int)b.Norm().Length - 1 + (int)Vec3.Zero.x; } }
}

namespace P5
{
	interface ILog { void Log(StringView s); void Warn(StringView s) { Log(scope $"warn: {s}"); } } class Mem : ILog { public List<String> mL = new .() ~ DeleteContainerAndItems!(_); public void Log(StringView s) { mL.Add(new String(s)); } } class App { ILog mLog; public this(ILog l) { mLog = l; } public void Run() { mLog.Log("start"); mLog.Warn(scope String("x")..Append('y')); } } class Program { public static int RunAll() { let m = scope Mem(); scope App(m).Run(); return m.mL[1] == "warn: xy" && m.mL.Count == 2 ? 0 : 1; } }
}

namespace P6
{
	class Program { static int Fib(int n) => n < 2 ? n : Fib(n - 1) + Fib(n - 2); static bool IsPrime(int n) { if (n < 2) return false; for (int d = 2; d * d <= n; d++) if (n % d == 0) return false; return true; } static void Swap<T>(ref T a, ref T b) { let t = a; a = b; b = t; } static void Sort<T>(Span<T> s) where int : operator T <=> T { for (int i = 1; i < s.Length; i++) for (int j = i; j > 0 && (s[j - 1] <=> s[j]) > 0; j--) Swap(ref s[j - 1], ref s[j]); } public static int RunAll() { int[?] a = .(5, 2, 9, 1); Sort<int>(a); String[] n = scope .("b", "a"); int c = 0; for (let i in 1...20) if (IsPrime(i)) c++; return a[0] * 1000 + a[3] - 1009 + Fib(10) - 55 + c - 8; } }
}

namespace P7
{
	class Account { private int64 mBal; public int64 Balance { get { return mBal; } private set { mBal = Math.Max(0, value); } } public Result<void, String> Take(int64 n) { if (n > mBal) return .Err("low"); Balance -= n; return .Ok; } public void Put(int64 n) => Balance += n; } class Program { public static int RunAll() { let a = scope Account(); a.Put(100); if (a.Take(30) case .Err) return 1; switch (a.Take(100)) { case .Ok: return 2; case .Err(let e): if (e != "low") return 3; } return (int)a.Balance - 70; } }
}

namespace P8
{
	enum Color : uint8 { Red = 1, Green = 2, Blue = 4, White = Red | Green | Blue; public bool Has(Color c) => (this & c) == c; public static Color Parse2(StringView s) { switch (s) { case "red": return .Red; case "green": return .Green; default: return .White; } } } class Program { public static int RunAll() { Color c = .Red | .Blue; c |= Color.Parse2("green"); if (c != .White || !c.Has(.Green)) return 1; c &= ~.Red; let s = c.Underlying; let n = scope String(); Color.Blue.ToString(n); return (int)s - 6 + (n == "Blue" ? 0 : 9); } }
}

namespace P9
{
	class Timer2 { public Event<delegate void(int)> OnTick ~ _.Dispose(); public void Run(int n) { for (int i < n) OnTick(i); } } class Counter { public int mN; public void Tick(int i) { mN += i; } } class Program { public static int RunAll() { let t = scope Timer2(); let c = scope Counter(); t.OnTick.Add(new => c.Tick); int k = 0; t.OnTick.Add(new [&k] (i) => { k++; }); t.Run(4); return c.mN - 6 + k - 4; } }
}

namespace P10
{
	static class Util { public static int CountIf<T>(this Span<T> s, delegate bool(T) p) { int n = 0; for (let v in s) if (p(v)) n++; return n; } public static void Each<T>(this List<T> l, delegate void(T) f) { for (let v in l) f(v); } public static TOut Fold2<T, TOut>(this List<T> l, TOut init, delegate TOut(TOut, T) f) { TOut a = init; for (let v in l) a = f(a, v); return a; } } class Program { public static int RunAll() { let l = scope List<int>() { 1, 2, 3, 4 }; int s = 0; l.Each(scope [&s] (v) => { s += v; }); Span<int> sp = l; int c = sp.CountIf(scope (v) => v % 2 == 0); double d = l.Fold2<int, double>(0.5, scope (a, v) => a + v); return s - 10 + c - 2 + (int)(d * 2) - 21; } }
}

namespace P11
{
	class Matrix { double[,] mD ~ delete _; public int Rows => mD.GetLength(0); public int Cols => mD.GetLength(1); public this(int r, int c) { mD = new double[r, c]; } public ref double this[int r, int c] { get { return ref mD[r, c]; } } public static Matrix operator *(Matrix a, Matrix b) { let m = new Matrix(a.Rows, b.Cols); for (int i < a.Rows) for (int j < b.Cols) { double s = 0; for (int k < a.Cols) s += a[i, k] * b[k, j]; m[i, j] = s; } return m; } } class Program { public static int RunAll() { let a = scope Matrix(2, 2); a[0, 0] = 1; a[0, 1] = 2; a[1, 0] = 3; a[1, 1] = 4; let m = a * a; defer delete m; return (int)(m[0, 0] + m[0, 1] + m[1, 0] + m[1, 1]) - 54; } }
}

namespace P12
{
	class Program { static void Words(StringView s, Dictionary<String, int> d) { for (let w in s.Split(' ', '\n')) { if (w.IsEmpty) continue; if (d.TryAddAlt(w, let k, let v)) { *k = new String(w); *v = 1; } else (*v)++; } } public static int RunAll() { let d = scope Dictionary<String, int>(); defer { for (let k in d.Keys) delete k; } Words("a b a\nc  a", d); int a = d["a"]; let keys = scope List<String>(); for (let k in d.Keys) keys.Add(k); keys.Sort(scope (x, y) => x <=> y); let o = scope String(); for (let k in keys) o.AppendF("{}{} ", k, d[k]); return a - 3 + (o == "a3 b1 c1 " ? 0 : 5); } }
}

namespace P13
{
	class Program { public static int RunAll() { let d = scope Dictionary<int, int>(); d[1] = 2; d[3] = 4; let l = scope List<int>(); l.AddRange(d.Keys); l.AddRange(d.Values); let h = scope HashSet<int>(); h.Add(7); for (let v in h) l.Add(v); let l2 = scope List<int>(); l2.AddRange(l); return l2.Count - 5; } }
}

namespace P14
{
	class Inv { public struct Item { public StringView mName; public int mQty; public float mPrice; } List<Item> mItems = new .() ~ delete _; public void Add(StringView n, int q, float p) { mItems.Add(.() { mName = n, mQty = q, mPrice = p }); } public float Total { get { float t = 0; for (let i in mItems) t += i.mQty * i.mPrice; return t; } } public ref Item Find(StringView n) { for (var i in ref mItems) if (i.mName == n) return ref i; Runtime.FatalError("none"); } public int RemoveAll(delegate bool(Item) p) { int c = 0; for (int i = mItems.Count - 1; i >= 0; i--) if (p(mItems[i])) { mItems.RemoveAt(i); c++; } return c; } } class Program { public static int RunAll() { let v = scope Inv(); v.Add("a", 2, 1.5f); v.Add("b", 1, 4); v.Find("a").mQty = 4; int r = v.RemoveAll(scope (i) => i.mPrice > 3); return (int)v.Total - 6 + r - 1; } }
}

namespace P15
{
	class Program { static int Parse(StringView s, out int rest) { rest = 0; int n = 0; for (int i = 0; i < s.Length; i++) { let c = s[i]; if (c >= '0' && c <= '9') n = n * 10 + (c - '0'); else { rest = s.Length - i; break; } } return n; } static bool TryGet(int k, out String v) { if (k == 1) { v = "one"; return true; } v = null; return false; } public static int RunAll() { int r; int n = Parse("123ab", out r); if (n != 123 || r != 2) return 1; if (TryGet(2, let s)) return 2; if (!TryGet(1, var t) || t != "one") return 3; Parse("5x", ?); return 0; } }
}

namespace P16
{
	class Program { static uint32 Crc(Span<uint8> d) { uint32 c = 0xFFFFFFFF; for (let b in d) { c ^= b; for (int k < 8) c = (c & 1) != 0 ? (c >> 1) ^ 0xEDB88320 : c >> 1; } return ~c; } public static int RunAll() { String s = "123456789"; let c = Crc(.((uint8*)s.Ptr, s.Length)); uint8 hi = (uint8)(c >> 24); uint16 w = (uint16)(c & 0xFFFF); int8 neg = (int8)hi; return c == 0xCBF43926 && hi == 0xCB && w == 0x3926 && neg < 0 ? 0 : 1; } }
}

namespace P17
{
	class Animal { public virtual void Say(String s) { s.Append("..."); } } class Dog : Animal { public override void Say(String s) { base.Say(s); s.Append("woof"); } } class Puppy : Dog { public new int mAge; public override void Say(String s) { s.Append("yip "); base.Say(s); } } class Program { static void Do(Animal a, String s) { if (let p = a as Puppy) s.AppendF("{} ", p.mAge); if (a is Dog && !(a is Puppy)) s.Append("dog "); a.Say(s); } public static int RunAll() { let s = scope String(); let p = scope Puppy() { mAge = 2 }; Do(p, s); return s == "2 yip ...woof" ? 0 : 1; } }
}

namespace P18
{
	class Program { public static int RunAll() { int sum = 0; outer: for (int i < 5) { for (int j < 5) { if (j == 3) continue outer; if (i == 3) break outer; sum += i * j; } } int k = 0; repeat { k++; if (k == 2) continue; } while (k < 4); while (true) { if (++k > 9) break; } for (int i = 10; i > 0; i -= 3) k += i; return sum - 9 + k - 32; } }
}

namespace P19
{
	class Cache<TK, TV> where TK : IHashable where TV : class, new, delete { Dictionary<TK, TV> mD = new .() ~ { for (let v in _.Values) delete v; delete _; }; public int mMade; public TV Get(TK k) { if (mD.TryGetValue(k, let v)) return v; let n = new TV(); mD[k] = n; mMade++; return n; } } class Thing { public int mX = 5; } class Program { public static int RunAll() { let c = scope Cache<String, Thing>(); c.Get("a").mX++; c.Get("a").mX++; c.Get("b"); return c.Get("a").mX - 7 + c.mMade - 2; } }
}

namespace P20
{
	struct Range2 : IEnumerable<int> { int mA, mB; public this(int a, int b) { mA = a; mB = b; } public Enumerator GetEnumerator() => .(this); public struct Enumerator : IEnumerator<int> { Range2 mR; int mI; public this(Range2 r) { mR = r; mI = r.mA; } public Result<int> GetNext() mut { if (mI >= mR.mB) return .Err; return mI++; } } } class Program { static int Sum<T>(T t) where T : concrete, IEnumerable<int> { int s = 0; for (let v in t) s += v; return s; } public static int RunAll() { int s = 0; for (let i in Range2(1, 5)) s += i; return s - 10 + Sum(Range2(0, 4)) - 6; } }
}

namespace P21
{
	class Program { const int N = 8; const String cName = "grid"; static int32[N] sRow = .(1, 2, 3, 4, 5, 6, 7, 8); static readonly (int dx, int dy)[4] cDirs = .((1, 0), (0, 1), (-1, 0), (0, -1)); public static int RunAll() { bool[N][N] g = default; g[1][2] = true; g[2][2] = true; g[3][2] = true; int c = 0; for (let d in cDirs) { let x = 2 + d.dx; let y = 2 + d.dy; if (x >= 0 && x < N && g[x][y]) c++; } int t = 0; for (let v in sRow) t += v; return c - 2 + t - 36 + cName.Length - 4; } }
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
