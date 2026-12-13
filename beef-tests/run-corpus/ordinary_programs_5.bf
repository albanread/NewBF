// expect: 0
// N40: ordinary programs: pools, a registry, an undo list, text in columns, lists of tuples.
using System.Collections;
using System;

namespace P1
{
	class Pool<T> where T : class, new, delete { static List<T> sFree = new .() ~ DeleteContainerAndItems!(_); public static int Free => sFree.Count; public static T Take() { if (sFree.IsEmpty) return new T(); return sFree.PopBack(); } public static void Give(T t) => sFree.Add(t); } class A { public int mX; } class B { } class Program { public static int RunAll() { let a = Pool<A>.Take(); a.mX = 5; Pool<A>.Give(a); let b = Pool<A>.Take(); int n = Pool<A>.Free; Pool<A>.Give(b); Pool<B>.Give(new B()); Pool<B>.Give(new B()); return b.mX - 5 + n + Pool<A>.Free - 1 + Pool<B>.Free - 2; } }
}

namespace P2
{
	class Singleton<T> where T : new, class, delete { static T sI ~ delete _; public static T Instance { get { if (sI == null) sI = new T(); return sI; } } } class Cfg : Singleton<Cfg> { public int mN = 4; } class Program { public static int RunAll() { Cfg.Instance.mN++; let c = Cfg.Instance; return c.mN - 5; } }
}

namespace P3
{
	class Registry { static Dictionary<String, function int(int)> sF = new .() ~ delete _; static this() { sF["dbl"] = => Dbl; sF["neg"] = (x) => -x; } static int Dbl(int v) => v * 2; public static Result<int> Call(StringView n, int v) { if (sF.TryGetValue(scope String(n), let f)) return f(v); return .Err; } } class Program { public static int RunAll() { if (Registry.Call("zip", 1) case .Ok) return 1; return Registry.Call("dbl", 4).Value - 8 + Registry.Call("neg", 4).Value + 4; } }
}

namespace P4
{
	struct Opt<T> { T mV; bool mH; public this(T v) { mV = v; mH = true; } public static Opt<T> None => default; public static implicit operator Opt<T>(T v) => .(v); public bool Has => mH; public T Or(T d) => mH ? mV : d; public Opt<U> Map<U>(delegate U(T) f) { if (!mH) return .None; return .(f(mV)); } } class Program { static Opt<int> Find(int[] a, int v) { for (int i < a.Count) if (a[i] == v) return i; return .None; } public static int RunAll() { let a = scope int[](4, 5, 6); let f = Find(a, 5).Map<float>(scope (x) => x * 1.5f); return (int)(f.Or(0) * 2) - 3 + Find(a, 9).Or(7) - 7 + (Opt<int>.None.Has ? 1 : 0); } }
}

namespace P5
{
	interface IComp { void Upd(float dt); } interface INamed { String Name { get; } } class Ent { List<Object> mC = new .() ~ DeleteContainerAndItems!(_); public T Add<T>(T c) where T : class { mC.Add(c); return c; } public T Get<T>() where T : class { for (let c in mC) if (let t = c as T) return t; return null; } public void Upd(float dt) { for (let c in mC) if (let u = c as IComp) u.Upd(dt); } } class Pos : IComp, INamed { public float mX; public float mV = 2; public void Upd(float dt) { mX += mV * dt; } public String Name => "pos"; } class Hp { public int mN = 3; } class Program { public static int RunAll() { let e = scope Ent(); e.Add(new Pos()); e.Add(new Hp()).mN--; e.Upd(0.5f); e.Upd(0.5f); INamed n = e.Get<Pos>(); return (int)e.Get<Pos>().mX - 2 + e.Get<Hp>().mN - 2 + (n.Name == "pos" ? 0 : 1) + (e.Get<String>() == null ? 0 : 1); } }
}

namespace P6
{
	class Undo { List<(delegate void() doIt, delegate void() undoIt)> mL = new .(); int mI; public ~this() { for (let p in mL) { delete p.doIt; delete p.undoIt; } delete mL; } public void Do(delegate void() a, delegate void() b) { mL.Add((a, b)); a(); mI++; } public bool Undo() { if (mI == 0) return false; mL[--mI].undoIt(); return true; } } class Doc { public int mV; } class Program { public static int RunAll() { let u = scope Undo(); let d = scope Doc(); u.Do(new () => { d.mV += 5; }, new () => { d.mV -= 5; }); u.Do(new () => { d.mV *= 3; }, new () => { d.mV /= 3; }); int a = d.mV; u.Undo(); int b = d.mV; u.Undo(); return a - 15 + b - 5 + d.mV + (u.Undo() ? 1 : 0); } }
}

namespace P7
{
	static class Bits { public static int Pop(uint64 v) { var v; int n = 0; while (v != 0) { v &= v - 1; n++; } return n; } public static bool Get(uint32 v, int i) => (v & (1 << i)) != 0; public static uint32 Rot(uint32 v, int n) => (v << n) | (v >> (32 - n)); public static uint32 Hash(StringView s) { uint32 h = 2166136261; for (let c in s.RawChars) { h ^= (uint8)c; h = h &* 16777619; } return h; } } class Program { public static int RunAll() { return Bits.Pop(0xFF00FF) - 16 + (Bits.Get(5, 2) && !Bits.Get(5, 1) ? 0 : 1) + (Bits.Rot(0x80000001, 4) == 0x18 ? 0 : 1) + (Bits.Hash("a") == 0xE40C292C ? 0 : 1); } }
}

namespace P8
{
	class Csv { public static void Split(StringView line, List<String> o) { let cur = scope String(); bool q = false; for (int i = 0; i < line.Length; i++) { let c = line[i]; switch (c) { case '"' when q && i + 1 < line.Length && line[i + 1] == '"': cur.Append('"'); i++; case '"': q = !q; case ',' when !q: o.Add(new String(cur)); cur.Clear(); default: cur.Append(c); } } o.Add(new String(cur)); } } class Program { public static int RunAll() { let l = scope List<String>(); defer { for (let s in l) delete s; } Csv.Split("a,\"b,\"\"c\",,d", l); return l.Count - 4 + (l[1] == "b,\"c" ? 0 : 1) + l[2].Length; } }
}

namespace P9
{
	class Sim { struct P { public float x, y, vx, vy; } P[] mP ~ delete _; public this(int n) { mP = new P[n]; for (int i < n) mP[i] = .() { x = i, vy = 1 }; } public void Step(float dt) { for (var p in ref mP) { p.vy -= 10 * dt; p.x += p.vx * dt; p.y += p.vy * dt; if (p.y < 0) { p.y = -p.y; p.vy = -p.vy * 0.5f; } } } public float E { get { float s = 0; for (let p in mP) s += p.y * 10 + 0.5f * (p.vx * p.vx + p.vy * p.vy); return s; } } } class Program { public static int RunAll() { let s = scope Sim(4); let e0 = s.E; for (int i < 100) s.Step(0.01f); return e0 == 2 && s.E < e0 && s.E >= 0 ? 0 : 1; } }
}

namespace P10
{
	class Program { static String Roman(int n, String o) { var n; const int[?] v = .(1000, 900, 500, 400, 100, 90, 50, 40, 10, 9, 5, 4, 1); const String[?] s = .("M", "CM", "D", "CD", "C", "XC", "L", "XL", "X", "IX", "V", "IV", "I"); for (int i < v.Count) while (n >= v[i]) { o.Append(s[i]); n -= v[i]; } return o; } static void Hex(uint32 v, String o) { for (int i = 28; i >= 0; i -= 4) o.Append("0123456789ABCDEF"[(int)((v >> i) & 0xF)]); } public static int RunAll() { let h = scope String(); Hex(0xCAFE1234, h); return (Roman(1994, scope .()) == "MCMXCIV" ? 0 : 1) + (h == "CAFE1234" ? 0 : 1); } }
}

namespace P11
{
	class Program { struct S { public int a; public int b; } static int F(int v) => v; public static int RunAll() { (S, int) x = (.() { a = 1, b = 2 }, 3); var y = x; bool r = x == y; y.0.b = 4; bool q = x == y; let l = scope List<(S s, String n)>(); l.Add((x.0, "a")); let i = l.IndexOf((x.0, "a")); let j = l.IndexOf((y.0, "a")); return (r && !q ? 0 : 1) + i + j + 1; } }
}

namespace P12
{
	class Program { static void A() { } static void B() { } public static int RunAll() { let l = scope List<(delegate void() f, int n)>(); delegate void() a = scope => A; delegate void() b = scope => B; l.Add((a, 1)); l.Add((b, 1)); return l.IndexOf((b, 1)) - 1 + (l.Contains((a, 2)) ? 1 : 0); } }
}

namespace P13
{
	class Hist<T> where T : IHashable { Dictionary<T, int> mD = new .() ~ delete _; public void Add(T k) { if (mD.TryAdd(k, ?, let p)) *p = 1; else (*p)++; } public int this[T k] => mD.GetValueOrDefault(k); public void Top(List<(T k, int n)> o) { for (let (k, n) in mD) o.Add((k, n)); o.Sort(scope (a, b) => b.n <=> a.n); } } class Program { public static int RunAll() { let h = scope Hist<char8>(); for (let c in "hello world".RawChars) h.Add(c); let l = scope List<(char8 k, int n)>(); h.Top(l); return l[0].n - 3 + (l[0].k == 'l' ? 0 : 1) + h['o'] - 2 + h['z']; } }
}

namespace P14
{
	class Writer { String mO; int mI; public this(String o) { mO = o; } public Writer Open(StringView t) { Indent(); mO.Append(t, " {\n"); mI++; return this; } public Writer Line(StringView f, params Object[] a) { Indent(); mO.AppendF(f, params a); mO.Append('\n'); return this; } public Writer Close() { mI--; Indent(); mO.Append("}\n"); return this; } void Indent() { mO.Append(' ', mI * 2); } } class Program { public static int RunAll() { let o = scope String(); scope Writer(o).Open("a").Line("x = {};", 5).Open("b").Line("y = {0} {1};", 1.5f, "q").Close().Close(); return o == "a {\n  x = 5;\n  b {\n    y = 1.5 q;\n  }\n}\n" ? 0 : 1; } }
}

namespace P15
{
	class Shape { public virtual float Area => 0; public static Shape Make(StringView k, float a, float b = 0) { switch (k) { case "circle": return new Circle(a); case "rect": return new Rect(a, b); default: return null; } } class Circle : Shape { float mR; public this(float r) { mR = r; } public override float Area => Math.PI_f * mR * mR; } class Rect : Shape { float mW, mH; public this(float w, float h) { mW = w; mH = h; } public override float Area { get { return mW * mH; } } } } class Program { public static int RunAll() { let c = Shape.Make("circle", 1); defer delete c; let r = Shape.Make("rect", 2, 3); defer delete r; return (int)(c.Area * 100) - 314 + (int)r.Area - 6 + (Shape.Make("x", 1) == null ? 0 : 1); } }
}

namespace P16
{
	class Lru { class N { public int k; public N p, n; } N mH, mT; Dictionary<int, N> mD = new .() ~ DeleteDictionaryAndValues!(_); int mC; public this(int c) { mC = c; } void Unlink(N x) { if (x.p != null) x.p.n = x.n; else mH = x.n; if (x.n != null) x.n.p = x.p; else mT = x.p; x.p = x.n = null; } void Front(N x) { x.n = mH; if (mH != null) mH.p = x; mH = x; mT ??= x; } public bool Touch(int k) { if (mD.TryGetValue(k, let x)) { Unlink(x); Front(x); return true; } if (mD.Count == mC) { let t = mT; Unlink(t); mD.Remove(t.k); delete t; } let y = new N() { k = k }; Front(y); mD[k] = y; return false; } } class Program { public static int RunAll() { let l = scope Lru(2); int h = 0; for (let k in int[](1, 2, 1, 3, 2, 3, 3)) if (l.Touch(k)) h++; return h - 3; } }
}

namespace P17
{
	class Program { static int sD; struct Scope2 : IDisposable { public int mN; public this(int n) { mN = n; } public void Dispose() { sD = sD * 10 + mN; } } static int F(int n) { using (Scope2(1)) { using (let s = Scope2(2)) { if (n == 0) return s.mN; } sD = sD * 10 + 9; } return 0; } public static int RunAll() { int a = F(0); let x = sD; sD = 0; F(1); return a - 2 + x - 21 + sD - 291; } }
}

namespace P18
{
	class Program { static int Classify(int a, int b) { switch ((a > 0, b > 0)) { case (true, true): return 1; case (true, false): return 2; case (false, true): return 3; case (false, false): return 4; default: return 5; } } static int Sign(float f) => f > 0 ? 1 : f < 0 ? -1 : 0; static int Tern(int n) => n % 15 == 0 ? 15 : n % 5 == 0 ? 5 : n % 3 == 0 ? 3 : 0; public static int RunAll() { return Classify(1, 1) - 1 + Classify(1, 0) - 2 + Classify(0, 1) - 3 + Classify(0, 0) - 4 + Sign(-2) + 1 + Tern(30) - 15 + Tern(9) - 3; } }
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
		return 0;
	}
}
