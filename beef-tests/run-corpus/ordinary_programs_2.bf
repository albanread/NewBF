// expect: 0
// N40: ordinary programs: a bank, a tree, visitors, a ring, formats, sorting.
using System.Collections;
using System;

namespace P1
{
	class Program { static int Grade(int s) { switch (s) { case 90...100: return 4; case 80..<90: return 3; case let x when x > 60: return 2; case 0, 1, 2: return 1; default: return 0; } } static String Kind(Object o) { if (o == null) return "null"; if (let s = o as String) return s; return "obj"; } public static int RunAll() { return Grade(95) * 1000 + Grade(85) * 100 + Grade(70) * 10 + Grade(1) - 4321 + (Kind(null) == "null" && Kind("q") == "q" ? 0 : 1); } }
}

namespace P2
{
	class Tree<T> where T : class, delete { class Node { public T mV ~ delete _; public Node mL ~ delete _; public Node mR ~ delete _; } Node mRoot ~ delete _; delegate int(T, T) mC ~ delete _; public this(delegate int(T, T) c) { mC = c; } public void Add(T v) { Node* at = &mRoot; while (*at != null) at = mC(v, (*at).mV) < 0 ? &(*at).mL : &(*at).mR; let n = new Node(); n.mV = v; *at = n; } public void Walk(delegate void(T) f) { Go(mRoot, f); } void Go(Node n, delegate void(T) f) { if (n == null) return; Go(n.mL, f); f(n.mV); Go(n.mR, f); } } class Program { public static int RunAll() { let t = scope Tree<String>(new (a, b) => a.CompareTo(b)); for (let w in String[]("pear", "apple", "fig")) t.Add(new String(w)); let o = scope String(); t.Walk(scope (s) => { o.Append(s); o.Append(' '); }); return o == "apple fig pear " ? 0 : 1; } }
}

namespace P3
{
	class Program { static mixin Max3(var a, var b, var c) { Math.Max(a, Math.Max(b, c)) } static mixin Check(bool ok) { if (!ok) return 7; } static int F(int n) { Check!(n > 2); return Max3!(n, 3, 5); } static Result<int> Half(int n) { if (n % 2 != 0) return .Err; return n / 2; } static Result<int> Quarter(int n) { let h = Try!(Half(n)); return Try!(Half(h)); } public static int RunAll() { int r = F(1) - 7 + F(9) - 9; if (Quarter(6) case .Ok) return 1; return r + Quarter(8).Value - 2; } }
}

namespace P4
{
	class Conn { public static int sOpen; public this() { sOpen++; } public ~this() { sOpen--; } public void Dispose() { } } class Program { static int Use(bool early) { let c = scope Conn(); defer { Conn.sOpen += 10; } if (early) return Conn.sOpen; let d = new Conn(); defer delete d; { let e = scope:: Conn(); } return Conn.sOpen; } public static int RunAll() { int a = Use(true); int b = Use(false); return a - 1 + b - 13 + Conn.sOpen - 20; } }
}

namespace P5
{
	struct Fixed { int32 mV; public this(int v) { mV = (.)(v << 8); } public static implicit operator Fixed(int v) => .(v); public static explicit operator int(Fixed f) => f.mV >> 8; public static Fixed operator +(Fixed a, Fixed b) { Fixed r = default; r.mV = a.mV + b.mV; return r; } public static Fixed operator -(Fixed a) { Fixed r = default; r.mV = -a.mV; return r; } public static int operator <=>(Fixed a, Fixed b) => a.mV <=> b.mV; public static Fixed operator ++(Fixed a) => a + 1; } class Program { public static int RunAll() { Fixed a = 3; a = a + 4; a++; let b = -a; if (b < a && a > 5) return (int)a - 8 + (int)b + 8; return 1; } }
}

namespace P6
{
	class Program { static int Sum(params int[] a) { int s = 0; for (let v in a) s += v; return s; } static int Def(int a, int b = 2, int c = 3) => a * 100 + b * 10 + c; static void Fmt(String o, StringView f, params Object[] a) { o.AppendF(f, params a); } public static int RunAll() { let s = scope String(); Fmt(s, "{0}-{1}", 4, "z"); return Sum() + Sum(1, 2, 3) - 6 + Def(1) - 123 + Def(1, c: 9) - 129 + (s == "4-z" ? 0 : 1); } }
}

namespace P7
{
	interface IVisitor { void Visit(Num n); void Visit(Add a); } abstract class Ex { public abstract void Accept(IVisitor v); } class Num : Ex { public int mV; public this(int v) { mV = v; } public override void Accept(IVisitor v) => v.Visit(this); } class Add : Ex { public Ex mA ~ delete _; public Ex mB ~ delete _; public this(Ex a, Ex b) { mA = a; mB = b; } public override void Accept(IVisitor v) => v.Visit(this); } class Eval : IVisitor { public int mR; public void Visit(Num n) { mR = n.mV; } public void Visit(Add a) { a.mA.Accept(this); let l = mR; a.mB.Accept(this); mR += l; } } class Program { public static int RunAll() { let e = scope Add(new Num(3), new Add(new Num(4), new Num(5))); let v = scope Eval(); e.Accept(v); return v.mR - 12; } }
}

namespace P8
{
	class Ring<T, TSize> where TSize : const int { T[TSize] mB; int mH, mN; public bool Push(T v) { if (mN == TSize) return false; mB[(mH + mN++) % TSize] = v; return true; } public bool Pop(out T v) { if (mN == 0) { v = default; return false; } v = mB[mH]; mH = (mH + 1) % TSize; mN--; return true; } public int Cap => TSize; } class Program { public static int RunAll() { let r = scope Ring<int, const 3>(); for (int i < 5) r.Push(i); int t = 0; while (r.Pop(let v)) t = t * 10 + v; return t - 12 + r.Cap - 3; } }
}

namespace P9
{
	static class Json { public static void Write(String o, Object v) { switch (v.GetType()) { case typeof(String): o.Append('"'); o.Append((String)v); o.Append('"'); case typeof(int): v.ToString(o); case typeof(bool): o.Append((bool)v ? "true" : "false"); default: o.Append("?"); } } } class Program { public static int RunAll() { let o = scope String(); Json.Write(o, "a"); Json.Write(o, scope box 5); Json.Write(o, scope box true); return o == "\"a\"5true" ? 0 : 1; } }
}

namespace P10
{
	class Game { enum State { Idle, Run, Dead } State mS = .Idle; float mT; int mL = 3; public void Update(float dt) { mT += dt; switch (mS) { case .Idle: if (mT > 1) { mS = .Run; mT = 0; } case .Run: if (mT >= 2) { mS = --mL > 0 ? .Idle : .Dead; mT = 0; } case .Dead: break; } } public int Lives => mL; public bool Dead => mS == .Dead; } class Program { public static int RunAll() { let g = scope Game(); int n = 0; while (!g.Dead && n < 1000) { g.Update(0.5f); n++; } return g.Lives + n - 21; } }
}

namespace P11
{
	class Bank { public enum Err { case NoFunds; case NoAccount; case Locked(int days); } Dictionary<int, int> mA = new .() ~ delete _; public Result<int, Err> Draw(int id, int n) { if (!mA.ContainsKey(id)) return .Err(.NoAccount); if (mA[id] < 0) return .Err(.Locked(-mA[id])); if (mA[id] < n) return .Err(.NoFunds); mA[id] -= n; return mA[id]; } public void Set(int id, int n) { mA[id] = n; } } class Program { public static int RunAll() { let b = scope Bank(); b.Set(1, 10); b.Set(2, -3); int r = 0; switch (b.Draw(1, 4)) { case .Ok(let v): r += v; case .Err: return 1; } if (b.Draw(2, 1) case .Err(.Locked(let d))) r += d; if (b.Draw(3, 1) case .Err(let e)) { if (e case .NoAccount) r++; } let q = b.Draw(1, 100); if (q case .Err(.NoFunds)) r++; return r - 11; } }
}

namespace P12
{
	class Grid<T> where T : struct { T[] mD ~ delete _; public readonly int W, H; public this(int w, int h) { W = w; H = h; mD = new T[w * h]; } public ref T this[int x, int y] { get { return ref mD[y * W + x]; } } public void Fill(T v) { for (var d in ref mD) d = v; } public delegate void(int x, int y, ref T v) Cell; public void Each(delegate void(int x, int y, ref T v) f) { for (int y < H) for (int x < W) f(x, y, ref this[x, y]); } } class Program { public static int RunAll() { let g = scope Grid<int>(3, 2); g.Fill(1); g[2, 1] += 4; g.Each(scope (x, y, v) => { v += x; }); return g[2, 1] - 7 + g[1, 0] - 2; } }
}

namespace P13
{
	class Base { protected int mP = 2; protected virtual int Calc() => mP; public int Run() => Calc(); public class Helper { public int Peek(Base b) => b.mP; } } class Der : Base { protected override int Calc() { return base.Calc() * 10 + mP; } public int Sib(Der o) => o.mP; } class Program { public static int RunAll() { let d = scope Der(); return d.Run() - 22 + d.Sib(scope Der()) - 2 + scope Base.Helper().Peek(d) - 2; } }
}

namespace P14
{
	static class Log { public static int sN; [Inline] public static void W(StringView f, params Span<Object> a) { sN++; } public static void E(StringView s, String f = Compiler.CallerFilePath, int l = Compiler.CallerLineNum) { sN += l > 0 ? 10 : 0; } } class Program { public static int RunAll() { Log.W("a {}", 1); Log.W("b"); Log.E("x"); return Log.sN - 12; } }
}

namespace P15
{
	class Program { static int8 sA = -5; public static int RunAll() { uint8 a = 200; uint8 b = 100; int c = a + b; int8 d = (int8)a; uint32 u = 0xFFFFFFFF; int64 big = (int64)u + 1; int16 s = -1; uint16 us = (uint16)s; char8 ch = 'a'; ch += 2; char8 ch2 = (char8)(ch + 1); int diff = ch2 - 'a'; float f = 7 / 2; float g = 7 / 2f; int sh = 1 << 4 | 3; uint8 m = a & 0xF0; a >>= 2; return c - 44 + d + 56 + (big == 0x100000000 ? 0 : 1) + us - 65535 + diff - 3 + (int)f - 3 + (int)(g * 2) - 7 + sh - 19 + m - 192 + a - 50 + sA + 5; } }
}

namespace P16
{
	class Program { static int Cnt(String s, char8 c) { int n = 0; for (let x in s.RawChars) if (x == c) n++; return n; } public static int RunAll() { let s = scope String("Hello, World"); int n = Cnt(s, 'l') - 3; s.Replace("World", "Beef"); n += s.Length - 11; let u = scope String(s)..ToUpper(); if (u != "HELLO, BEEF") return 1; n += s.IndexOf("Beef") - 7; if (!s.StartsWith("Hell") || !s.EndsWith('f') || s.Contains('z')) return 2; s.Remove(0, 7); if (s != "Beef") return 3; s.Insert(0, "Corned "); let t = StringView(s, 7); if (t != "Beef") return 4; String[] p = scope .("a", "b"); let j = scope String(); j.Join(", ", p); if (j != "a, b") return 5; return n; } }
}

namespace P17
{
	class Program { struct Pt : this(int x, int y); struct Rc { public Pt a; public Pt b; public int W => b.x - a.x; public bool Has(Pt p) => p.x >= a.x && p.x < b.x && p.y >= a.y && p.y < b.y; } public static int RunAll() { Rc r = .() { a = .(1, 1), b = .(4, 5) }; r.a.x = 2; var q = r; q.a.x = 0; let t = (r.W, q.W); return t.0 - 2 + t.1 - 4 + (r.Has(.(3, 3)) && !r.Has(.(1, 1)) ? 0 : 1); } }
}

namespace P18
{
	class Person { public String Name { get; private set; } public int Age; public this(StringView n, int a) { Name = new String(n); Age = a; } public ~this() { delete Name; } public static int operator <=>(Person a, Person b) => a.Age <=> b.Age; } class Program { public static int RunAll() { let l = new List<Person>(); defer { DeleteContainerAndItems!(l); } l.Add(new .("Bo", 30)); l.Add(new .("Al", 20)); l.Add(new .("Cy", 25)); l.Sort(scope (a, b) => a.Age - b.Age); let o = scope String(); for (let p in l) o.Append(p.Name); if (o != "AlCyBo") return 1; let i = l.FindIndex(scope (p) => p.Name == "Cy"); l.Sort(scope (a, b) => -(a.Age <=> b.Age)); return i - 1 + (l[0].Name == "Bo" ? 0 : 2); } }
}

namespace P19
{
	class Program { static int sC; static int Side(int v) { sC++; return v; } public static int RunAll() { int? a = null; int? b = 5; int c = a ?? b ?? Side(9); int? d = a + b; bool e = a.HasValue || b.Value > 4; String s = null; int n = s?.Length ?? -1; s ??= "ab"; if (d != null || !e) return 1; a = 3; if (a == 3 && a.TryGetValue(let q)) c += q; return c - 8 + n + 1 + s.Length - 2 + sC; } }
}

namespace P20
{
	class Program { [CRepr] struct Hdr { public uint16 magic; public uint8 ver; public uint32 size; } [Union] struct FI { public float f; public uint32 u; } public static int RunAll() { Hdr h = .() { magic = 0xBEEF, ver = 1, size = 10 }; uint8* p = (uint8*)&h; FI x = default; x.f = 1; Hdr* hp = &h; hp.size += 2; var arr = scope uint8[16]*; Internal.MemSet(arr, 7, 16); int s = 0; for (int i < 16) s += arr[i]; void* v = p; return sizeof(Hdr) - 8 + p[0] - 0xEF + (x.u == 0x3F800000 ? 0 : 1) + (int)((Hdr*)v).size - 12 + s - 112; } }
}

namespace P21
{
	class Program { static T Best<T>(Span<T> s, delegate bool(T, T) b) { T r = s[0]; for (let v in s[1...]) if (b(v, r)) r = v; return r; } static void Map<A, B>(Span<A> s, List<B> o, function B(A) f) { for (let v in s) o.Add(f(v)); } static int Sq(int v) => v * v; public static int RunAll() { int[4] a = .(3, 8, 1, 5); let m = Best<int>(a, scope (x, y) => x > y); let o = scope List<int>(); Map<int, int>(a, o, => Sq); let f = scope List<float>(); Map<int, float>(a, f, (x) => x * 0.5f); return m - 8 + o[1] - 64 + (int)(f[0] * 2) - 3; } }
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
