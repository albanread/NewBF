// expect: 0
// N40: array Ptr and IsEmpty, events, chars of a text, extensions that name new types, flags enums.
using System.Collections;
using System;

namespace P1
{
	class Program { static void D(out int[] r) { r = new .[](1, 2); }
		public static int RunAll() { D(let a); int n = a[1]; delete a; return n - 2; } }
}

namespace P2
{
	class Program { static void D(out int[] r) { r = new int[](1, 2); }
		public static int RunAll() { int[] a; D(out a); int n = a[1]; delete a; return n - 2; } }
}

namespace P3
{
	class Program { static int[] sA;
		public static int RunAll() { sA = new .[](4, 5); int n = sA[1]; delete sA; return n - 5; } }
}

namespace P4
{
	class Program {
		public static int RunAll() { StringView v = "hello world"; v.RemoveFromStart(6); v.RemoveFromEnd(1); if (v != "worl") return 1; v.Adjust(1); if (v != "orl") return 2; return 0; } }
}

namespace P5
{
	class Program {
		public static int RunAll() { int n = 0; for (let k in StringView[?]("x", "y", "xx")) n += k.Length + @k.Index * 10; for (let k in int[2](4, 5)) n += k; for (let k in scope int[](1, 2)) n += k; return n - 46; } }
}

namespace P6
{
	class Button { public Event<delegate void(int)> mOn ~ _.Dispose(); }
	class Counter { public int mN; public void Hit(int n) { mN += n; } }
	class Program {
		public static int RunAll() { let c = scope Counter(); let bt = scope Button(); int seen = 0; bt.mOn.Add(new => c.Hit); bt.mOn.Add(new [&] (n) => { seen += n; }); bt.mOn(1); bt.mOn(2); Console.WriteLine("{} {}", c.mN, seen); return 0; } }
}

namespace P7
{
	delegate int Bin(int a, int b);
	class Program {
		public static int RunAll() { Bin none = null; if (none != null) return 1; let r = none?.Invoke(1, 2); if (r != null) return 2; none = scope (a, b) => a + b; return none?.Invoke(1, 2) == 3 ? 0 : 3; } }
}

namespace P8
{
	class Program {
		public static int RunAll() { char32 c = 'a'; char32 d = c.ToUpper; return (int)d - 65; } }
}

namespace P9
{
	class Program {
		public static int RunAll() { int n = 0; for (let c in "ab".DecodedChars) { char32 d = c.ToUpper; n += (int)d; } return n - 65 - 66; } }
}

namespace P10
{
	class Program {
		public static int RunAll() { char32 c = 'a'; bool u = true; char32 d = u ? c.ToUpper : c.ToLower; return (int)d - 65; } }
}

namespace P11
{
	enum E { A, B = 5 }
	class Es { public struct En : IEnumerator<E> { int mI; public Result<E> GetNext() mut { if (mI == 2) return .Err; mI++; return mI == 1 ? E.B : .A; } } public En GetEnumerator() => .(); }
	class Program {
		public static int RunAll() { let s = scope String(); let l = scope Es(); for (let e in l) { s.AppendF("{} ", e); switch (e) { case .A: s.Append("a"); case .B: s.Append("b"); } } let k = scope List<E>() { E.B }; for (let e in k) if (e == .B) s.Append(e.ToString(.. scope .())); Console.WriteLine(s); return s == "B bA aB" ? 0 : 1; } }
}

namespace P12
{
	class Bag<T> { public T mV; }
	extension Bag<T> { public Result<T> Get(bool b) { if (b) return .Ok(mV); return .Err; } public Result<T> Gone() { return .Err; } public T? May(bool b) => b ? mV : null; }
	class Program {
		public static int RunAll() { let b = scope Bag<int32>(); b.mV = 4; return b.mV - 4; } }
}

namespace P13
{
	class Bag<T> { public T mV; public Result<T> Get(bool b) { if (b) return .Ok(mV); return .Err; } }
	class Program {
		public static int RunAll() { let b = scope Bag<int32>(); b.mV = 4; return b.mV - 4; } }
}

namespace P14
{
	enum A { X = 1, Y = 2, Z = .X | .Y, W = X | Y }
	class Program {
		public static int RunAll() { return (int)A.Z - 3; } }
}

namespace P15
{
	enum A { Struct = 1, Enum = 2, Function = 8, Types = .Struct | .Enum | .Function }
	class Program {
		public static int RunAll() { return (int)A.Types - 11; } }
}

namespace P16
{
	enum A { None = 0, X = 1, Y = 2, Z = 4, All = .X | .Y | .Z, NotX = .All & ~.X, Most = ~.Z }
	class Program {
		public static int RunAll() { if ((int)A.NotX != 6 || (int)A.Most != -5) return 1; A a = .X | .Z; a |= .Y; if (a != .All) return 2; a &= ~.Y; if (a.HasFlag(.Y) || !a.HasFlag(.X)) return 3; return 0; } }
}

namespace P17
{
	enum A : uint32 { X = 1, Y = 2, Z = 4, All = 0xFFFFFFFF, Most = .All & ~.Z, Top = 1 << 31 }
	class Program {
		public static int RunAll() { if ((uint32)A.Most != 0xFFFFFFFB || A.Top.Underlying != 0x80000000) return 1; return 0; } }
}

namespace P18
{
	enum A : uint8 { X = 1, Y = 2, N = ~.X }
	class Program {
		public static int RunAll() { return (uint8)A.N == 0xFE ? 0 : 1; } }
}

namespace P19
{
	namespace P { enum A { X = 1, Top = 2, Most = 3 } }
	namespace R { enum A : uint32 { X = 1, Y = 2, Z = 4, All = 0xFFFFFFFF, Most = .All & ~.Z, Top = 1 << 31 }
	class Q { public static int Run() { if ((uint32)A.Most != 0xFFFFFFFB) return 1; if (A.Top.Underlying != 0x80000000) return 2; A a = .Top; if (a.Underlying != 0x80000000) return 3;  return 0; } } }
	class Program {
		public static int RunAll() { return R.Q.Run(); } }
}

namespace P20
{
	namespace P { enum A { X = 1, Top = 2, Most = 3 } }
	namespace R { enum A : uint8 { X = 1, N = ~.X }
	class Q { public static int Run() { if ((uint8)A.N != 0xFE) return 1; if (sizeof(A) != 1) return 2; A a = .N; if (a.Underlying != 0xFE) return 3; let l = scope List<A>(); l.Add(a); if (l[0] != .N) return 4; return 0; } } }
	class Program {
		public static int RunAll() { return R.Q.Run(); } }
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
