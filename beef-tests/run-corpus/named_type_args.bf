// expect: 0
// N40: enums, characters, int64 and uint64 are type arguments of their own.
using System.Collections;
using System;

namespace P1
{
	class Program { static int F(int a) => 1; static int F(int64 a) => 2;
		public static int RunAll() { int64 x = 3; int y = 3; return F(x) == 2 && F(y) == 1 ? 0 : 1; } }
}

namespace P2
{
	class Program { static int F<T>(T a) => typeof(T) == typeof(int64) ? 2 : 1;
		public static int RunAll() { int64 x = 3; int y = 3; return F(x) == 2 && F(y) == 1 ? 0 : 1; } }
}

namespace P3
{
	class Program {
		public static int RunAll() { int64 x = 3; int y = 3; let s = scope String(); x.GetType().GetName(s); s.Append(" "); y.GetType().GetName(s); return typeof(int) == typeof(int64) ? 1 : 0; } }
}

namespace P4
{
	class Program {
		public static int RunAll() { Object o = scope box (int64)5; if (o is int) return 1; if (!(o is int64)) return 2; Object p = scope box (int)5; if (p is int64) return 3; if (p is int) return 0; return 4; } }
}

namespace P5
{
	class B5<T> { public static int sN; }
	class Program {
		public static int RunAll() { B5<int>.sN = 4; B5<int64>.sN = 5; return B5<int>.sN - 4; } }
}

namespace P6
{
	class Program { static int F(uint a) => 1; static int F(uint64 a) => 2;
		public static int RunAll() { uint64 x = 3; uint y = 3; return F(x) == 2 && F(y) == 1 ? 0 : 1; } }
}

namespace P7
{
	class Program {
		public static int RunAll() { Variant v = Variant.Create<int64>(5); if (v.VariantType == typeof(int)) return 1; return v.VariantType == typeof(int64) ? 0 : 2; } }
}

namespace P8
{
	enum E { A, B }
	class Program { static void N<T>(String s) { typeof(T).GetName(s); }
		public static int RunAll() { let s = scope String(); N<E>(s); return s == "E" ? 0 : 1; } }
}

namespace P9
{
	enum E { A, B }
	class Program { static void N<T>(T t, String s) { t.ToString(s); }
		public static int RunAll() { let s = scope String(); N(E.B, s); return s == "B" ? 0 : 1; } }
}

namespace P10
{
	enum E { A, B }
	class Program { static void N<T>(T t, String s) { s.AppendF("{}", t); }
		public static int RunAll() { let s = scope String(); N(E.B, s); return s == "B" ? 0 : 1; } }
}

namespace P11
{
	enum E { A, B }
	class Bx11<T> { public T mV; public override void ToString(String s) { s.AppendF($"{mV}:{typeof(T)}"); } }
	class Program {
		public static int RunAll() { let s = scope String(); let b = scope Bx11<E>(); b.mV = .B; b.ToString(s); return s == "B:P11.E" ? 0 : 1; } }
}

namespace P12
{
	class A { public int mA = 1; public int mN; public this(int n) { mN = n; } }
	class C : A { static int sN = 5; public int mB = 2; public this() : base(Get()) { } static int Get() { sN++; return sN; } }
	class Program {
		public static int RunAll() { let c = scope C(); return c.mN == 6 && c.mB == 2 && c.mA == 1 ? 0 : 1; } }
}

namespace P13
{
	class P { public int A { get; set; } = 3; public int B = A + 1; public int C = B + 1; }
	class Program {
		public static int RunAll() { let p = scope P(); return p.B == 4 && p.C == 5 ? 0 : 1; } }
}

namespace P14
{
	enum E { A, B }
	class C { public int mK; public this(E e) { mK = (int)e; } public this(int n) { mK = 100 + n; } }
	class Program {
		public static int RunAll() { let c = scope C(E.B); let d = scope C(.B); return c.mK == 1 && d.mK == 1 ? 0 : 1; } }
}

namespace P15
{
	enum E { A, B }
	struct S { public int mK; public this(E e) { mK = (int)e; } public this(int n) { mK = 100 + n; } }
	class Program {
		public static int RunAll() { let c = S(E.B); S d = .(.B); return c.mK == 1 && d.mK == 1 ? 0 : 1; } }
}

namespace P16
{
	class Program { static int F(List<int> a) => 1; static int F(List<int64> a) => 2;
		public static int RunAll() { let x = scope List<int64>(); let y = scope List<int>(); return F(x) == 2 && F(y) == 1 ? 0 : 1; } }
}

namespace P17
{
	enum E { A, B }
	enum F { C, D }
	class Program { static bool Is<T>(Object o) => o is T;
		public static int RunAll() { Object o = scope box E.A; return Is<E>(o) && !Is<int8>(o) && !Is<F>(o) ? 0 : 1; } }
}

namespace P18
{
	enum E { A, B }
	class Program {
		public static int RunAll() { let l = scope List<E>() { .A, .B }; let d = scope Dictionary<E, String>(); d[.B] = "b"; let s = scope String(); for (let e in l) { e.ToString(s); if (d.TryGetValue(e, let v)) s.Append(v); } for (let (k, v) in d) { k.ToString(s); } s.AppendF("{}", l[0]); return s == "ABbBA" ? 0 : 1; } }
}

namespace P19
{
	enum E { A, B }
	class Program { static List<T> Mk<T>(T a, T b) { let l = new List<T>(); l.Add(a); l.Add(b); return l; }
		public static int RunAll() { List<E> l = Mk(E.A, E.B); defer delete l; let m = Mk<E>(.B, .B); defer delete m; l.AddRange(m); return l.Count - 4; } }
}

namespace P20
{
	enum E { A, B }
	class Program { static List<T> Mk<T>(params T[] a) { let l = new List<T>(); for (let x in a) l.Add(x); return l; } static List<T> Two<T>(T a) => Mk(a, a);
		public static int RunAll() { List<E> l = Two(E.B); defer delete l; String s = scope .(); for (let x in l) s.AppendF("{}", x); return s == "BB" ? 0 : 1; } }
}

namespace P21
{
	enum E { A, B }
	class Program { static E? Find(List<E> l, E e) { for (let x in l) if (x == e) return x; return null; } static Result<E> Get(int n) { if (n > 1) return .Err; return (E)n; }
		public static int RunAll() { let l = scope List<E>(); l.Add(.B); if (Find(l, .B) != .B || Find(l, .A) != null) return 1; if (Get(1) case .Ok(let v) && v == .B) { if (Get(4) case .Err) return 0; } return 2; } }
}

namespace P22
{
	enum E { A, B }
	class Program {
		public static int RunAll() { E[] a = scope .(.B, .A, .B); Span<E> sp = a; int n = 0; for (let e in sp) if (e == .B) n++; let l = scope List<E>(); l.AddRange(a); l.AddRange(sp); l.Sort(scope (x, y) => (int)x <=> (int)y); return n == 2 && l.Count == 6 && l[0] == .A && l[5] == .B ? 0 : 1; } }
}

namespace P23
{
	enum E { A, B }
	interface ISh<T> { T Get(); }
	class C : ISh<E> { public E Get() => .B; }
	class Program { static T G<T>(ISh<T> s) => s.Get();
		public static int RunAll() { let c = scope C(); ISh<E> i = c; return G(i) == .B && G<E>(c) == .B && i.Get() == .B ? 0 : 1; } }
}

namespace P24
{
	enum E { A, B }
	class Program { delegate T Mk<T>(T a);
		public static int RunAll() { Mk<E> m = scope (a) => a == .A ? .B : .A; Func<E, int> f = scope (e) => (int)e; let l = scope List<Func<E, int>>(); l.Add(f); return m(.A) == .B && f(.B) == 1 && l[0](.B) == 1 ? 0 : 1; } }
}

namespace P25
{
	class Program {
		public static int RunAll() { let l = scope List<char8>(); l.Add('a'); l.Add((char8)98); String s = scope .(); for (let c in l) s.Append(c); s.AppendF("{}", l[0]); let b = scope List<uint8>(); b.Add(97); s.AppendF("{}", b[0]); return s == "aba97" ? 0 : 1; } }
}

namespace P26
{
	class Program { static void Show<T>(T t, String s) { s.AppendF("{},", t); }
		public static int RunAll() { String s = scope .(); Show('a', s); Show((uint8)97, s); Show((int64)3, s); Show(3, s); char8 c = 'q'; Show(c, s); return s == "a,97,3,3,q," ? 0 : 1; } }
}

namespace P27
{
	enum E { A, B }
	class Program { static (T, int) Pair<T>(T t) => (t, 1);
		public static int RunAll() { let p = Pair(E.B); (E, int) q = Pair(E.A); let l = scope List<(E e, int n)>(); l.Add((.B, 3)); return p.0 == .B && q.0 == .A && l[0].e == .B ? 0 : 1; } }
}

namespace P28
{
	enum E { A, B }
	class Node28<T> { public T mV; public Node28<T> mNext; public this(T v, Node28<T> n = null) { mV = v; mNext = n; } }
	class Program { static int Count<T>(Node28<T> n) { int c = 0; var n; while (n != null) { c++; n = n.mNext; } return c; }
		public static int RunAll() { let a = scope Node28<E>(.A); let b = scope Node28<E>(.B, a); return Count(b) - 2; } }
}

namespace P29
{
	enum E { A, B }
	class Program { static void Swap<T>(ref T a, ref T b) { let t = a; a = b; b = t; }
		public static int RunAll() { E a = .A, b = .B; Swap(ref a, ref b); E[2] f = .(.A, .B); Swap(ref f[0], ref f[1]); return a == .B && f[0] == .B ? 0 : 1; } }
}

namespace P30
{
	enum E { A, B }
	class Program { typealias EL = List<E>; typealias X = E; static int F(List<E> l) => l.Count;
		public static int RunAll() { let a = scope EL(); a.Add(.A); let b = scope List<X>(); return F(a) + F(b) - 1; } }
}

namespace P31
{
	class Program {
		public static int RunAll() { int64 x = 3; List<int64> l = scope .(); l.Add(x); l.Add(4); let d = scope Dictionary<int64, uint64>(); d[x] = 5; for (int64 i in l) { if (d.ContainsKey(i) != (i == 3)) return 1; } int64? n = l[0]; if (n != 3) return 2; int64[] a = scope .(1, 2); l.AddRange(a); Span<int64> s = l; return s.Length == 4 && s[1] == 4 && Math.Max(x, 2) == 3 && Math.Max(l[0], l[1]) == 4 ? 0 : 3; } }
}

namespace P32
{
	enum E { A, B }
	class Program { static T Mk<T>(T a, T b) { return b; }
		public static int RunAll() { let m = Mk<E>(.B, .B); return (int)m - 1; } }
}

namespace P33
{
	enum E { A, B }
	class Program { static T Mk<T>(T a, T b) { return b; }
		public static int RunAll() { E m = Mk<E>(.B, .B);  let q = Mk(E.A, E.B); return (int)m - 1; } }
}

namespace P34
{
	enum E { A, B }
	class Program { static List<T> Mk<T>(T a, T b) { return new List<T>(); }
		public static int RunAll() { let m = Mk<E>(.B, .B);  delete m; return 0; } }
}

namespace P35
{
	enum E { A, B }
	class Program {
		public static int RunAll() { let l = scope List<E>() { .B, .A, .B}; l.Sort(scope (x, y) => (int)x <=> (int)y);  return l[0] == .A ? 0 : 1; } }
}

namespace P36
{
	enum E { A, B }
	class Program {
		public static int RunAll() { let l = scope List<int>() { 3, 1, 2}; l.Sort(scope (x, y) => (int)x <=> (int)y);  return l[0] == 1 ? 0 : 1; } }
}

namespace P37
{
	enum E { A, B }
	class Program {
		public static int RunAll() { E[] a = scope .(.B, .A, .B); Span<E> sp = a; int n = 0; for (let e in sp) if (e == .B) n++; return n == 2 ? 0 : 1; } }
}

namespace P38
{
	class Program { static T Mk<T>(params T[] a) { return a[0]; }
		public static int RunAll() { return Mk(1, 2) - 1; } }
}

namespace P39
{
	class Program { static T Mk<T>(params T[] a) { return a[0]; }  static T Two<T>(T a) => Mk(a, a);
		public static int RunAll() { return Two(1) - 1; } }
}

namespace P40
{
	class Program { static T Mk<T>(params Span<T> a) { return a[0]; }  static T Two<T>(T a) => Mk(a, a);
		public static int RunAll() { return Two(1) - 1; } }
}

namespace P41
{
	enum E { A, B }
	class Program {
		public static int RunAll() { E[] a = scope .(.B, .A, .B); Span<E> sp = a; Console.WriteLine("{} {} {} {}", sp.Length, sp[0], (int)sp[1], (int)sp[2]); for (E e in sp) Console.WriteLine((int)e); return 0; } }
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
		if (P26.Program.RunAll() != 0) { Console.WriteLine("P26: {}", P26.Program.RunAll()); return 26; }
		if (P27.Program.RunAll() != 0) { Console.WriteLine("P27: {}", P27.Program.RunAll()); return 27; }
		if (P28.Program.RunAll() != 0) { Console.WriteLine("P28: {}", P28.Program.RunAll()); return 28; }
		if (P29.Program.RunAll() != 0) { Console.WriteLine("P29: {}", P29.Program.RunAll()); return 29; }
		if (P30.Program.RunAll() != 0) { Console.WriteLine("P30: {}", P30.Program.RunAll()); return 30; }
		if (P31.Program.RunAll() != 0) { Console.WriteLine("P31: {}", P31.Program.RunAll()); return 31; }
		if (P32.Program.RunAll() != 0) { Console.WriteLine("P32: {}", P32.Program.RunAll()); return 32; }
		if (P33.Program.RunAll() != 0) { Console.WriteLine("P33: {}", P33.Program.RunAll()); return 33; }
		if (P34.Program.RunAll() != 0) { Console.WriteLine("P34: {}", P34.Program.RunAll()); return 34; }
		if (P35.Program.RunAll() != 0) { Console.WriteLine("P35: {}", P35.Program.RunAll()); return 35; }
		if (P36.Program.RunAll() != 0) { Console.WriteLine("P36: {}", P36.Program.RunAll()); return 36; }
		if (P37.Program.RunAll() != 0) { Console.WriteLine("P37: {}", P37.Program.RunAll()); return 37; }
		if (P38.Program.RunAll() != 0) { Console.WriteLine("P38: {}", P38.Program.RunAll()); return 38; }
		if (P39.Program.RunAll() != 0) { Console.WriteLine("P39: {}", P39.Program.RunAll()); return 39; }
		if (P40.Program.RunAll() != 0) { Console.WriteLine("P40: {}", P40.Program.RunAll()); return 40; }
		if (P41.Program.RunAll() != 0) { Console.WriteLine("P41: {}", P41.Program.RunAll()); return 41; }
		return 0;
	}
}
