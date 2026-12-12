// expect: 0
// N40: mixins with ref, out and default parameters and of another type; [CRepr], [Packed] and [Align]; views as keys.
using System.Collections;
using System;

namespace P1
{
	class Program {
		public static int RunAll() { let d = scope Dictionary<StringView, double>(); d["pi"] = 3; return (int)d["pi"] - 3; } }
}

namespace P2
{
	class Program {
		public static int RunAll() { let d = scope Dictionary<StringView, double>(); d["pi"] = 3; if (d.TryGetValue("pi", let v)) return (int)v - 3; return 1; } }
}

namespace P3
{
	struct V : IHashable { public int x, y; public this(int a, int b) { x = a; y = b; } public int GetHashCode() => x; public static bool operator==(V a, V b) => a.x == b.x && a.y == b.y; }
	class Program {
		public static int RunAll() { let d = scope Dictionary<V, int>(); d[.(1, 2)] = 5; d[.(1, 3)] = 6; if (d.ContainsKey(.(9, 9))) return 1; let l = scope List<V>() { .(3, 4) }; if (!l.Contains(.(3, 4)) || l.IndexOf(.(1, 1)) != -1) return 2; return d[.(1, 2)] - 5; } }
}

namespace P4
{
	struct Head { public uint8 mTag; public uint32 mLen; public uint8[3] mPad; }
	class Program {
		public static int RunAll() { Console.WriteLine("{} {} {}", sizeof(Head), strideof(Head), alignof(Head)); return 0; } }
}

namespace P5
{
	[Packed] struct Head { public uint8 mTag; public uint32 mLen; public uint8[3] mPad; }
	class Program {
		public static int RunAll() { Console.WriteLine("{} {} {}", sizeof(Head), strideof(Head), alignof(Head)); return 0; } }
}

namespace P6
{
	[CRepr] struct Head { public uint8 mTag; public uint32 mLen; public uint8[3] mPad; }
	struct O { public Head h; public uint8 b; }
	class Program {
		public static int RunAll() { Console.WriteLine("{} {} {}", sizeof(O), strideof(O), alignof(O)); return offsetof(O, b) - 12; } }
}

namespace P7
{
	[CRepr] struct E { int8 a; int32 b; int8 c; } [CRepr] struct I : E { public int8 mD; } [Packed] struct J { public int8 mA; public int32 mB; } [Align(16)] struct Pp { public int32 a; public int8 b; } [Packed(2), Ordered] struct R { int8 mA; int32 mB; }
	class Program {
		public static int RunAll() { if (sizeof(E) != 12 || sizeof(I) != 16 || offsetof(I, mD) != 12) return 1; if (sizeof(J) != 5 || alignof(J) != 1 || strideof(J) != 5 || offsetof(J, mB) != 1) return 2; if (sizeof(Pp) != 5 || strideof(Pp) != 16 || alignof(Pp) != 16) return 3; if (sizeof(R) != 6 || alignof(R) != 2) return 4; J[3] js = default; js[1].mB = 0x01020304; js[1].mA = 9; J k = js[1]; k.mB++; if (k.mB != 0x01020305 || js[1].mA != 9) return 5; uint8* p = (uint8*)&js; if (p[5] != 9 || p[6] != 4 || p[9] != 1) return 6; Pp[2] ps = default; ps[1].a = 7; if ((int)(void*)&ps[1] - (int)(void*)&ps[0] != 16 || ((int)(void*)&ps[0] & 15) != 0) return 7; let l = scope List<J>(); l.Add(k); l.Add(js[1]); if (l[1].mB != 0x01020304 || l[0].mB != 0x01020305) return 8; return 0; } }
}

namespace P8
{
	class Help { public static int sN; public int mV = 4; public static mixin Add(int n) { sN += n; } public mixin Bump(int by = 2) { mV += by; mV } public static mixin Out(out int a) { a = 5; } }
	class Program {
		public static int RunAll() { Help.Add!(3); let h = scope Help(); let v = h.Bump!(); h.Bump!(10); Help.Out!(var q); Help.Out!(out q); if (Help.sN != 3 || v != 6 || h.mV != 16 || q != 5) return 1; return 0; } }
}

namespace P9
{
	class Nd { public Nd mNext; public int mI; public mixin Link(Nd o) { mNext = o; o.mI = mI + 1; } }
	struct Sv { public int a; public mixin Twice() { this.a *= 2; } }
	class Program {
		public static int RunAll() { let a = scope Nd(); let b = scope Nd(); a.mI = 3; a.Link!(b); if (a.mNext != b || b.mI != 4) return 1; Sv sv = .() { a = 3 }; sv.Twice!(); return sv.a - 6; } }
}

namespace P10
{
	class Outer { static int sK = 2; static mixin K(int n) { n + sK } public class In { public int Go() => K!(3); } }
	class Program {
		public static int RunAll() { return scope Outer.In().Go() - 5; } }
}

namespace P11
{
	class G<T> { public T mV; public mixin Set(T v) { mV = v; } public mixin Get() { mV } }
	class Program {
		public static int RunAll() { let g = scope G<int>(); g.Set!(5); let w = scope G<float>(); w.Set!(2); return g.Get!() + (int)w.Get!() - 7; } }
}

namespace P12
{
	class Program { static mixin Max(var a, var b) { a > b ? a : b } static mixin Each(List<int> l, int by) { for (var v in ref l) v += by; } static mixin RetIf(int n) { if (n > 2) return n; } static int F(int n) { RetIf!(n); return 0; }
		public static int RunAll() { int a = 3; let l = scope List<int>() { 1, 2 }; Each!(l, 3); if (l[0] != 4 || l[1] != 5) return 1; if (Max!(a, 2) != 3 || Max!(2.5f, 1) != 2.5f) return 2; if (F(1) != 0 || F(5) != 5) return 3; return 0; } }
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
