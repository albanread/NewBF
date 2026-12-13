// expect: 0
// ordinary programs: enums as sets, jumps, properties of bases, extensions, mixins, wraps
using System.Collections;
using System;

namespace P1
{
	class Program { enum Perm { None = 0, R = 1, W = 2, X = 4, RW = .R | .W, All = RW | X } static void Show(Perm p, String o) { if (p == .None) { o.Append('-'); return; } if (p.HasFlag(.R)) o.Append('r'); if ((p & .W) != 0) o.Append('w'); if (p & .X == .X) o.Append('x'); } public static int RunAll() { let o = scope String(); Show(.RW, o); Show(.All & ~.W, o); Show(0, o); Perm p = .R; p |= .X; p &= ~Perm.R; p ^= .W; Show(p, o); return o == "rwrx-wx" && (int)p == 6 && p.Underlying == 6 ? 0 : 1; } }
}

namespace P2
{
	class Program { static int F(int n) { int r = 0; outer: for (int i < n) { for (int j < n) { if (j == 2) continue outer; if (i == 3) break outer; r += 10 * i + j; } r += 1000; } switch (r) { case 1: return -1; case 63: r++; fallthrough; case 2: r++; case 3 when r > 5: r = 0; default: r = 7; } return r; } public static int RunAll() { return F(5) - 65; } }
}

namespace P3
{
	class Base<T> { protected T mV; public virtual T V { get => mV; set { mV = value; } } public virtual void Reset() { mV = default; } } class Counter : Base<int> { public int mSets; public override int V { get => base.V + 1; set { mSets++; base.V = value; } } public override void Reset() { base.Reset(); mSets = 0; } } class Program { public static int RunAll() { let c = scope Counter(); c.V = 4; c.V += 2; Base<int> b = c; int r = b.V; b.Reset(); return r - 8 + c.mSets + c.V - 1; } }
}

namespace P4
{
	class Cfg { public String mName = new .("x") ~ delete _; public List<int> mL = new .() ~ delete _; public Cfg mSub ~ delete _; public (int a, int b) mT; public int? mOpt; } class Program { public static int RunAll() { let c = scope Cfg() { mT = (1, 2), mOpt = 4, mSub = new .() { mOpt = null } }; c.mL.Add(3); c.mName.Set("hey"); c.mT.b += c.mL[0]; c.mSub.mName.Append("y"); if (c.mOpt.HasValue) c.mOpt = c.mOpt.Value * 2; c.mOpt += 1; let q = c.mSub?.mSub?.mName; int z = c.mSub.mOpt ?? 7; return c.mT.b - 5 + c.mOpt.Value - 9 + z - 7 + (q == null ? 0 : 1) + c.mSub.mName.Length - 2; } }
}

namespace P5
{
	class Program { static mixin Max3(var a, var b, var c) { let t = a > b ? a : b; t > c ? t : c } static mixin Need(bool b) { if (!b) return -1; } static mixin Scoped(int n) { let s = scope:mixin String(); for (int i < n) s.Append('z'); s } static int F(int x) { Need!(x > 0); let s = Scoped!(x); return s.Length + Max3!(1, x, 3); } public static int RunAll() { return F(5) - 10 + F(0) + 1 + (int)Max3!(1.5f, 2.5f, 0.5f) - 2; } }
}

namespace P6
{
	interface IShape { float Area(); float Twice() => Area() * 2; static IShape Make(int k); } struct Sq : IShape { public float s; public float Area() => s * s; public static IShape Make(int k) => null; } class Ci : IShape { public float Area() => 3; public float Twice() => 7; public static IShape Make(int k) => null; } class Program { static float Sum(params IShape[] a) { float t = 0; for (let x in a) t += x.Twice(); return t; } static float G<T>(T t) where T : IShape => t.Twice(); public static int RunAll() { Sq q = .() { s = 2 }; let c = scope Ci(); return (int)Sum(q, c) - 15 + (int)G(q) - 8 + (int)G(c) - 7; } }
}

namespace P7
{
	class Program { static int8 Wrap(int8 a) => a &+ 1; static uint8 Sat(int v) => (.)Math.Clamp(v, 0, 255); public static int RunAll() { int8 m = int8.MaxValue; uint16 u = 0xFFFF; u++; int32 sh = -16 >> 2; uint32 us = (uint32)0xF0000000 >> 28; int64 big = 1L << 40; char8 c = 'a'; c += 2; c++; char32 w = 'é'; uint8 b = Sat(300); int32 neg = (.)-5; int mod = -7 % 3; return Wrap(m) == int8.MinValue && u == 0 && sh == -4 && us == 15 && big == 1099511627776 && c == 'd' && (int)w == 0xE9 && b == 255 && neg == -5 && mod == -1 && c - 'a' == 3 ? 0 : 1; } }
}

namespace P8
{
	class Animal { public virtual StringView Say() => "..."; } class Dog : Animal { public override StringView Say() => "woof"; public int Tail => 3; } class Puppy : Dog { public new int Tail => 1; } class Program { public static int RunAll() { Animal a = scope Puppy(); int r = 0; if (a is Dog) r++; if (let d = a as Dog) r += d.Tail; if (var p = a as Puppy) r += p.Tail * 10; let x = scope Animal() as Dog; if (x == null) r += 100; Object o = a; if (o is Animal && !(o is String)) r += 1000; if (a.Say() == "woof") r += 5; return r - 1119; } }
}

namespace P9
{
	class Program { static int Len(Object o) { if (let s = o as String) return s.Length; return -1; } static int Over(int a) => 1; static int Over(float a) => 2; static int Over(StringView a) => 3; static int Over(Object a) => 4; static int Over(int[] a) => 5; static int Over(char8 a) => 6; public static int RunAll() { int8 b = 3; return Over(1) - 1 + Over(b) - 1 + Over(1.0f) - 2 + Over("s") - 3 + Over(scope Program()) - 4 + Over(scope int[1]) - 5 + Over('c') - 6 + Len("abc") - 3 + Len(null) + 1; } }
}

namespace P10
{
	class Program { typealias Map = Dictionary<StringView, List<int>>; static void Put(Map m, StringView k, int v) { if (m.TryAdd(k, ?, let l)) *l = new .(); m[k].Add(v); } public static int RunAll() { Map m = scope .(); defer { for (let v in m.Values) delete v; } Put(m, "a", 1); Put(m, "b", 2); Put(m, "a", 3); int s = 0; for (let (k, l) in m) for (let x in l) s += x * (k == "a" ? 10 : 1); return s - 42 + m["a"].Count - 2; } }
}

namespace P11
{
	class Program { static int Parse(StringView s, out int used) { used = 0; int v = 0; bool neg = false; for (let c in s.RawChars) { if (@c.Index == 0 && c == '-') { neg = true; used++; continue; } if (!c.IsDigit) break; v = v * 10 + (c - '0'); used++; } if (neg) v = -v; return v; } public static int RunAll() { let a = Parse("-12x", let u); Parse("34", var u2); u2 += 1; int u3; let b = Parse("5 ", out u3); return a + 12 + u - 3 + u2 - 3 + b - 5 + u3 - 1; } }
}

namespace P12
{
	class Program { static int Main2() { int x; if (DateOk(3)) x = 1; else x = 2; int y; switch (x) { case 1: y = 10; case 2: y = 20; default: y = 30; } int z; while (true) { z = y; break; } int w; do { w = z + 1; } while (w < 5); bool ok; int q; ok = DateOk(1) && (q = 3) == 3; int t; if (x == 1) { t = 1; } else { return 5; } return w - 11 + t - 1 + (ok ? 0 : 1); } static bool DateOk(int n) => n > 0; public static int RunAll() { return Main2(); } }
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
		return 0;
	}
}
