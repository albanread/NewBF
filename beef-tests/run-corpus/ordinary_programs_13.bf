// expect: 0
// ordinary programs: word counts, sieves, shapes, command lines, states with properties
using System.Collections;
using System;

namespace P1
{
	class Program { [Align(16)] struct V4 { public float x, y, z, w; public this(float a) { x = a; y = a; z = a; w = a; } } public static int RunAll() { let l = scope List<V4>(); for (int i < 9) l.Add(V4(i)); float s = 0; for (let v in l) s += v.w; V4[] a = scope V4[3]; a[2] = V4(2); return (int)s - 36 + (int)a[2].y - 2; } }
}

namespace P2
{
	class Program { struct Small { public uint8 r, g, b; } public static int RunAll() { let l = scope List<Small>(); for (int i < 10) { Small s; s.r = (.)i; s.g = 1; s.b = 2; l.Add(s); } l.Insert(3, .()); l.RemoveAt(0); l.Sort(scope (a, b) => b.r <=> a.r); Small[10] b = ?; l.CopyTo(b); int t = 0; for (let x in b) t += x.r; return t - 45 + b[0].r - 9; } }
}

namespace P3
{
	class Program { static Result<void, StringView> Go(int n) { if (n > 2) return .Err("big"); return .Ok; } static Result<int, StringView> Twice(int n) { Try!(Go(n)); return n * 2; } public static int RunAll() { let a = Twice(2), b = Twice(3); int r = a.Value - 4; if (b case .Err(let e)) r += e == "big" ? 0 : 1; else r += 2; return r; } }
}

namespace P4
{
	class Program { typealias Pair = (String name, int v); static void Top(Dictionary<String, int> d, List<Pair> o) { for (let kv in d) o.Add((kv.key, kv.value)); o.Sort(scope (a, b) => { let c = b.v <=> a.v; return c != 0 ? c : a.name <=> b.name; }); } public static int RunAll() { let d = scope Dictionary<String, int>(); for (let w in "b a c b a b".Split(' ')) { if (d.TryAdd(scope:: String(w), let k, let v)) *v = 1; else (*v)++; } let o = scope List<Pair>(); Top(d, o); return o[0].name == "b" && o[0].v == 3 && o[2].name == "c" ? 0 : 1; } }
}

namespace P5
{
	class Program { static int sMade, sGone; class R { public this() { sMade++; } public ~this() { sGone++; } } struct Own<T> : IDisposable where T : class, delete, new { T mP; public static Own<T> Make() { Own<T> o; o.mP = new T(); return o; } public T Get => mP; public void Dispose() mut { delete mP; mP = null; } } public static int RunAll() { { using (let o = Own<R>.Make()) { if (o.Get == null) return 9; } var p = Own<R>.Make(); defer p.Dispose(); for (int i < 3) { let q = scope R(); if (i == 1) continue; } } return sMade - 5 + sGone - 5; } }
}

namespace P6
{
	class Program { class Bits { uint64[] mW ~ delete _; public int Count { get; } public this(int n) { mW = new uint64[(n + 63) / 64]; Count = n; } public bool this[int i] { get => (mW[i >> 6] & (1UL << (i & 63))) != 0; set { if (value) mW[i >> 6] |= 1UL << (i & 63); else mW[i >> 6] &= ~(1UL << (i & 63)); } } public int Ones() { int n = 0; for (var w in mW) while (w != 0) { w &= w - 1; n++; } return n; } } public static int RunAll() { let b = scope Bits(200); for (int i = 2; i < 200; i++) b[i] = true; for (int i = 2; i * i < 200; i++) if (b[i]) for (int j = i * i; j < 200; j += i) b[j] = false; return b.Ones() - 46 + (b[199] ? 0 : 1); } }
}

namespace P7
{
	interface IShape { float Area(); StringView Kind => "shape"; } struct Sq : IShape { public float s; public float Area() => s * s; } class Circle : IShape { public float r; public float Area() { return Math.PI_f * r * r; } public StringView Kind => "circle"; } class Program { static float Sum<T>(List<T> l) where T : IShape { float t = 0; for (let x in l) t += x.Area(); return t; } public static int RunAll() { let l = scope List<IShape>(); l.Add(scope Circle() { r = 1 }); l.Add(scope box Sq() { s = 2 }); let m = scope List<Sq>() { .() { s = 3 } }; return Math.Abs(Sum(l) - 7.14159f) < 0.001f && Sum(m) == 9 && l[0].Kind == "circle" && l[1].Kind == "shape" ? 0 : 1; } }
}

namespace P8
{
	class Program { static String[] sArgs = new .("-n", "5", "--name=bob", "file") ~ delete _; struct Opts { public int n; public StringView name; public StringView file; public bool bad; } static Opts Parse(Span<String> a) { Opts o = .(); int i = 0; while (i < a.Length) { let s = a[i++]; if (s == "-n") { if (i < a.Length && int.Parse(a[i]) case .Ok(let v)) { o.n = v; i++; } else o.bad = true; } else if (s.StartsWith("--name=")) o.name = s.Substring(7); else if (s.StartsWith('-')) o.bad = true; else o.file = s; } return o; } public static int RunAll() { let o = Parse(sArgs); let p = Parse(scope String[]("-n", "x")); return o.n - 5 + (o.name == "bob" && o.file == "file" && !o.bad && p.bad ? 0 : 1); } }
}

namespace P9
{
	class Program { static mixin Max3(var a, var b, var c) { Math.Max(a, Math.Max(b, c)) } static mixin Req(var r) { if (r case .Err) return -1; r.Value } static int P(StringView s) { let v = Req!(int.Parse(s)); return v + Max3!(1, 5, 3); } public static int RunAll() { return P("10") - 15 + P("x") + 1; } }
}

namespace P10
{
	class Program { enum State { case Idle; case Run(float t); case Dead(StringView why); public bool Alive => !(this case .Dead); public mut State Step(float dt) { switch (this) { case .Idle: this = .Run(0); case .Run(let t): this = t + dt > 1 ? .Dead("tired") : .Run(t + dt); case .Dead: } return this; } } public static int RunAll() { return 0; } }
}

namespace P11
{
	class Program { enum State { case Idle; case Run(float t); case Dead(StringView why); public bool Alive => !(this case .Dead); public void Step(float dt) mut { switch (this) { case .Idle: this = .Run(0); case .Run(let t): this = t + dt > 1 ? .Dead("tired") : .Run(t + dt); case .Dead: } } } public static int RunAll() { State s = .Idle; int n = 0; while (s.Alive) { s.Step(0.4f); n++; } if (s case .Dead(let w) && w == "tired") return n - 4; return 9; } }
}

namespace P12
{
	class Program { enum State { case Idle; case Run(float t); public bool Alive => this case .Idle; } public static int RunAll() { State s = .Idle; return s.Alive ? 0 : 1; } }
}

namespace P13
{
	class Program { enum State { case Idle; case Run(float t); public bool Alive { get { return this case .Idle; } } } public static int RunAll() { State s = .Idle; return s.Alive ? 0 : 1; } }
}

namespace P14
{
	class Program { enum State { case Idle; case Run(float t); public bool Alive() { return this case .Idle; } } public static int RunAll() { State s = .Idle; return s.Alive() ? 0 : 1; } }
}

namespace P15
{
	class Program { enum State { case Idle; case Run(float t); case Dead(StringView w); public bool Alive => !(this case .Dead); } public static int RunAll() { State s = .Idle; return s.Alive ? 0 : 1; } }
}

namespace P16
{
	class Program { enum State { case Idle; case Run(float t); case Dead(StringView w); public bool Alive => true; } public static int RunAll() { State s = .Idle; return s.Alive ? 0 : 1; } }
}

namespace P17
{
	enum State { case Idle; case Run(float t); case Dead(StringView w); public bool Alive => true; } class Program { public static int RunAll() { State s = .Idle; return s.Alive ? 0 : 1; } }
}

namespace P18
{
	class Program { static int F(int[] a) => 1; static int F(Span<int> a) => 2; static int F(List<int> a) => 3; public static int RunAll() { int[3] b = .(1, 2, 3); int[] c = scope .(1); return F(b) - 2 + F(c) - 1; } }
}

namespace P19
{
	class A { public int F(int[] a) => 1; public int F(Span<int> a) => 2; public int F(List<int> a) => 3; } class Program { public static int RunAll() { int[3] b = .(1, 2, 3); int[] c = scope .(1); let a = scope A(); return a.F(b) - 2 + a.F(c) - 1; } }
}

namespace P20
{
	class Program { public static int RunAll() { int[3] b = ?; int[] c = scope int[3]; let l = scope List<int>() { 1, 2, 3 }; l.CopyTo(c); l.CopyTo(b); Span<int> s = c; l.CopyTo(s); let m = scope List<int>(); l.CopyTo(m); return b[2] + c[2] + m[2] + s[2] - 12; } }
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
		return 0;
	}
}
