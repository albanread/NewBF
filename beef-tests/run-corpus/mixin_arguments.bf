// expect: 0
// N40: a mixin's arguments are the caller's, whatever the mixin calls its parameters; delegates and lambdas given to mixins.
using System.Collections;
using System;

namespace P1
{
	class Program { static void P(Span<int> a) { for (int i = 0; i < 1; i++) { Swap!(a[0], a[i + 1]); } } public static int RunAll() { int[3] a = .(1, 2, 3); P(a); return a[0] - 2; } }
}

namespace P2
{
	class Program { static void P(Span<int> a, List<int> l) { int k = 0; int i = 1; Swap!(a[k], a[i]); Swap!(l[k], l[i]); } public static int RunAll() { int[3] a = .(1, 2, 3); let l = scope List<int>() { 1, 2 }; P(a, l); return a[0] - 2 + l[0] - 2; } }
}

namespace P3
{
	class Program { static void P(Span<int> a) { int k = 0; int i = 1; Swap!(a[k], a[i]); } public static int RunAll() { int[3] a = .(1, 2, 3); P(a); return a[0] - 2; } }
}

namespace P4
{
	class Program { static void I(ref int a) { a++; } static void P(Span<int> a) { I(ref a[1]); int* p = &a[0]; *p = 9; a[2]--; ref int r = ref a[2]; r = 8; } public static int RunAll() { int[3] a = .(1, 2, 3); P(a); return a[0] - 9 + a[1] - 3 + a[2] - 8; } }
}

namespace P5
{
	class Program { static void P(Span<String> a) { Swap!(a[0], a[1]); } public static int RunAll() { String[2] a = .("a", "b"); P(a); return a[0] == "b" ? 0 : 1; } }
}

namespace P6
{
	class Program { struct S { public int x; } static void P(Span<S> a) { Swap!(a[0], a[1]); Swap!(a[0].x, a[1].x); Swap!(a[0].x, a[1].x); } public static int RunAll() { S[2] a = .(.() { x = 1 }, .() { x = 2 }); P(a); return a[0].x - 2; } }
}

namespace P7
{
	class Program { public static int RunAll() { int[3] z = .(1, 2, 3); Span<int> a = z; Swap!(a[0], a[1]); return a[0] - 2; } }
}

namespace P8
{
	class Program { public static int RunAll() { int[3] z = .(1, 2, 3); Span<int> b = z; Swap!(b[0], b[1]); return b[0] - 2; } }
}

namespace P9
{
	class Program { static mixin Sub(int a, int b) { a - b } static mixin Max(var a, var b) { (a > b) ? a : b } public static int RunAll() { int a = 1; int b = 10; return Sub!(b, a) - 9 + Sub!(b + a, a + b) + Max!(b, a) - 10 + Sub!(Sub!(b, a), a) - 8; } }
}

namespace P10
{
	class Program { enum E { A, B, C } static mixin Two(var e, var n) { let t = e; int k = n; k + (int)t } public static int RunAll() { E n = .C; int e = 5; var t = 1; String k = "kk"; let r = Two!(n, e); t++; k = "abc"; switch (n) { case .C: return r - 7 + t - 2 + k.Length - 3; default: return 1; } } }
}

namespace P11
{
	class Program { static mixin Run(var f, int x) { f(x) } public static int RunAll() { delegate int(int) x = scope (v) => v * 2; int f = 4; int r = Run!(x, f); return r - 8 + x(5) - 10 + f - 4; } }
}

namespace P12
{
	class Program { static mixin Put(int[] a, int i) { a[i] = i; a.Count } public static int RunAll() { int[] i = scope int[3]; int a = 2; int r = Put!(i, a); return r - 3 + i[2] - 2 + i.Count - 3; } }
}

namespace P13
{
	class Program { static mixin Run(var f, int x) { f(x) } static mixin Two(delegate int(int) g, function int(int) h) { g(1) + h(2) } static int D(int v) => v * 3; delegate int(int) mF = new (v) => v + 1 ~ delete _; void Go() { int r = Run!(mF, 1); sR = r + Two!(mF, => D); } static int sR; public static int RunAll() { let p = scope Program(); p.Go(); return sR - 10; } }
}

namespace P14
{
	class Program { static int sCnt; static mixin Guard(var v, var dflt) { if (v == null) return dflt; v } static int Len(String s) { let v = Guard!(s, -1); return v.Length; } static mixin Each(var l, delegate void(int) f) { for (let v in l) f(v); } static mixin Tmp(int n) { scope:mixin String()..AppendF("{}", n) } public static int RunAll() { let v = scope List<int>() { 1, 2 }; int f = 0; Each!(v, scope [&] (x) => { f += x; }); let s = Tmp!(42); return Len(null) + 1 + Len("abc") - 3 + f - 3 + s.Length - 2; } }
}

namespace P15
{
	class Vec { public float x, y; public this(float x, float y) { this.x = x; this.y = y; } public static mixin Dot(Vec a, Vec b) { a.x * b.x + a.y * b.y } } class Program { static mixin Clamp(var v, var lo, var hi) { if (v < lo) v = lo; else if (v > hi) v = hi; } public static int RunAll() { let b = scope Vec(1, 2); let a = scope Vec(3, 4); float d = Vec.Dot!(b, a); int hi = 12; int lo = 3; Clamp!(hi, lo, 10); return (int)d - 11 + hi - 10; } }
}

namespace P16
{
	class Program { static mixin M(int n) { int t = n * 2; t + 1 } public static int RunAll() { int t = 5; int r = M!(t) + M!(t + 1) + t; for (int n < 3) r += M!(n); return r - 29 - 9; } }
}

namespace P17
{
	class Program { public static int RunAll() { mixin Add(int a) { tot += a; } int tot = 0; return 0; } }
}

namespace P18
{
	class Program { public static int RunAll() { int tot = 0; mixin Add(int a) { tot += a; } int a = 4; Add!(a); Add!(a * 2); mixin Two(int k) { Add!(k); Add!(k + 1); } Two!(a); return tot - 21; } }
}

namespace P19
{
	class Program { static Result<int> P(StringView s) { if (s == "x") return .Err; return (int)s.Length; } static Result<int> Both(StringView a, StringView b) { int val = Try!(P(a)); int result = Try!(P(b)); return val * 10 + result; } public static int RunAll() { if (Both("ab", "x") case .Ok) return 1; return Both("ab", "abc").Value - 23; } }
}

namespace P20
{
	class Res { public int mN; } class Program { static Res sA; public static int RunAll() { Res val = new Res(); DeleteAndNullify!(val); sA = new Res(); DeleteAndNullify!(sA); List<String> value = new .(); value.Add(new String("a")); ClearAndDeleteItems!(value); int c = value.Count; DeleteContainerAndItems!(value); Dictionary<String, String> container = new .(); container[new String("k")] = new String("v"); DeleteDictionaryAndKeysAndValues!(container); return val == null && sA == null ? c : 1; } }
}

namespace P21
{
	class Program { static mixin Run(var f, int x) { f(x) } delegate int(int) mF = new (v) => v + 1 ~ delete _; int Go() { int r = Run!(mF, 1); return r; } public static int RunAll() { let p = scope Program(); return p.Go() - 2; } }
}

namespace P22
{
	class Program { static mixin Two(delegate int(int) g) { g(1) } delegate int(int) mF = new (v) => v + 1 ~ delete _; int Go() { int r = Two!(mF); return r; } public static int RunAll() { let p = scope Program(); return p.Go() - 2; } }
}

namespace P23
{
	class Program { static mixin Two(function int(int) g) { g(1) } static int D(int v) => v * 3; public static int RunAll() { return Two!(=> D) - 3 + Two!((x) => x) - 1; } }
}

namespace P24
{
	class Program { static mixin Two(delegate int(int) g) { g(1) } static int D(int v) => v * 3; public static int RunAll() { return Two!(=> D) - 3 + Two!(scope (x) => x) - 1 + Two!((x) => x) - 1; } }
}

namespace P25
{
	class Program { static mixin Each(List<int> l, delegate void(int) f) { for (let v in l) f(v); } public static int RunAll() { let v = scope List<int>() { 1, 2 }; int f = 0; Each!(v, scope [&] (x) => { f += x; }); return f - 3; } }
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
		if (P22.Program.RunAll() != 0) { Console.WriteLine("P22: {}", P22.Program.RunAll()); return 22; }
		if (P23.Program.RunAll() != 0) { Console.WriteLine("P23: {}", P23.Program.RunAll()); return 23; }
		if (P24.Program.RunAll() != 0) { Console.WriteLine("P24: {}", P24.Program.RunAll()); return 24; }
		if (P25.Program.RunAll() != 0) { Console.WriteLine("P25: {}", P25.Program.RunAll()); return 25; }
		return 0;
	}
}
