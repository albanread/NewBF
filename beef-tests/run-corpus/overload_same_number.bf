// expect: 0
// N40: overloads that differ only in int and int64, in enums or in characters; constants and overloads; what a where clause asks.
using System.Collections;
using System;

namespace P1
{
	class Program { static int F(char8 a) => 1; static int F(uint8 a) => 2;
		public static int RunAll() { uint8 x = 3; char8 y = 'a'; return F(x) == 2 && F(y) == 1 && F('b') == 1 ? 0 : 1; } }
}

namespace P2
{
	enum E { A }
	enum G { B }
	class Program { static int F(E a) => 1; static int F(G a) => 2; static int F(int8 a) => 3;
		public static int RunAll() { E x = .A; G y = .B; return F(x) == 1 && F(y) == 2 && F((int8)4) == 3 ? 0 : 1; } }
}

namespace P3
{
	class C { public int mN; public this(int a) { mN = 1; } public this(int64 a) { mN = 2; } }
	class Program {
		public static int RunAll() { int64 x = 3; let a = scope C(x); let b = scope C(4); return a.mN == 2 && b.mN == 1 ? 0 : 1; } }
}

namespace P4
{
	class C { public virtual int F(int a) => 1; public virtual int F(int64 a) => 2; }
	class D : C { public override int F(int64 a) => 4; }
	class Program {
		public static int RunAll() { int64 x = 3; C a = scope D(); return a.F(x) == 4 && a.F(3) == 1 ? 0 : 1; } }
}

namespace P5
{
	class Program { static int F(List<int> a) => 1; static int F(List<int64> a) => 2; static int F(List<uint64> a) => 3;
		public static int RunAll() { let x = scope List<int64>(); let y = scope List<int>(); return F(x) == 2 && F(y) == 1 ? 0 : 1; } }
}

namespace P6
{
	class Program { static int F(int a, int64 b) => 1; static int F(int64 a, int b) => 2;
		public static int RunAll() { int64 x = 3; int y = 3; return F(x, y) == 2 && F(y, x) == 1 ? 0 : 1; } }
}

namespace P7
{
	enum E { A }
	enum G { B }
	class C { public int mN; public this(E a) { mN = 1; } public this(G a) { mN = 2; } }
	class Program {
		public static int RunAll() { let a = scope C(G.B); let b = scope C(E.A); return a.mN == 2 && b.mN == 1 ? 0 : 1; } }
}

namespace P8
{
	class C { public int mN; public this(int a) { mN = 1; } public this(int64 a) { mN = 2; } }
	class D : C { public this(int64 a) : base(a) { } public this(int a) : base(a) { } public this(uint8 c) : this((int64)c) { mN += 5; } }
	class Program {
		public static int RunAll() { int64 x = 3; let a = scope D(x); let b = scope D((int)4); let c = scope D((uint8)1); let d = scope D(4); return a.mN == 2 && b.mN == 1 && c.mN == 7 && d.mN == 7 ? 0 : 1; } }
}

namespace P9
{
	struct S { public int mN; public this(char8 a) { mN = 1; } public this(uint8 a) { mN = 2; } }
	class Program {
		public static int RunAll() { uint8 x = 3; let a = S(x); let b = S('a'); S c = .(x); return a.mN == 2 && b.mN == 1 && c.mN == 2 ? 0 : 1; } }
}

namespace P10
{
	[Reflect(.All)] class A { public int64 mA = 5; public int mB = 6; public char8 mC = 'x'; public uint8 mD = 3; public int64 F(int64 a, uint64 b) => a + (int64)b; }
	class Program {
		public static int RunAll() { for (let f in typeof(A).GetFields()) { let s = scope String(); f.FieldType.GetName(s); Console.Write("{} {} ", f.Name, s); } let m = typeof(A).GetMethod("F").Value; let s = scope String(); m.GetParamType(0).GetName(s); m.GetParamType(1).GetName(s); m.ReturnType.GetName(s); Console.WriteLine(s); let a = scope A(); let r = m.Invoke(a, (int64)4, (uint64)3).Value; return r.Get<int64>() == 7 && m.ReturnType == typeof(int64) ? 0 : 1; } }
}

namespace P11
{
	interface I { }
	class C : I { }
	class Program {
		public static int RunAll() { I i = scope C(); return i.GetType() == typeof(C) ? 0 : 1; } }
}

namespace P12
{
	class Program { static int MethodA(int8 v) => 1; static int MethodA(uint8 v) => 2; static int MethodA(int16 v) => 3; static int MethodA(int v) => 4;
		public static int RunAll() { return MethodA(1) == 1 && MethodA(240) == 2 && MethodA(1000) == 3 && MethodA(1000000) == 4 ? 0 : 1; } }
}

namespace P13
{
	class Program { static int MethodA(int8 v) => 1; static int MethodA(uint8 v) => 2; static int MethodA(int16 v) => 3; static int MethodA(int32 v) => 4;
		public static int RunAll() { Console.WriteLine("{} {} {} {}", MethodA(1), MethodA(240), MethodA(1000), MethodA(1000000)); return 0; } }
}

namespace P14
{
	class Program { static int MethodA(int8 v) => 1; static int MethodA(uint8 v) => 2; static int MethodA(int16 v) => 3; static int MethodA(int v) => 4;
		public static int RunAll() { Console.WriteLine("{} {} {} {}", MethodA(1), MethodA(240), MethodA(1000), MethodA(1000000)); return 0; } }
}

namespace P15
{
	interface I { }
	class C : I { }
	struct S : I { }
	class Program {
		public static int RunAll() { I i = scope C(); S s = .(); I j = s; return ((Object)i).GetType() == typeof(C) && ((Object)j).GetType() == typeof(S) ? 0 : 1; } }
}

namespace P16
{
	class Program { static int MethodB<T>(T foo) where T : class, delete { return 1; } static int MethodB<T>(T foo) where T : struct { return 2; } static int MethodB<K, V>((K key, V value) foo) where K : var where V : var { return 3; } 
		public static int RunAll() { Console.WriteLine("{} {}", MethodB(11), MethodB(("A", "B"))); return 0; } }
}

namespace P17
{
	class Program { static int MethodB<T>(T foo) where T : class, delete { return 1; } static int MethodB<T>(T foo) where T : struct { return 2; } static int MethodC<T>(T val) where T : struct { return MethodB(val); }
		public static int RunAll() { Console.WriteLine("{} {}", MethodB(11), MethodC(5)); return 0; } }
}

namespace P18
{
	class Program {  static int MethodB<T>(T foo) { return 2; } static int MethodB<K, V>((K key, V value) foo) { return 3; } static int MethodC<T>(T val) where T : struct { return MethodB(val); }
		public static int RunAll() { Console.WriteLine("{} {}", MethodB(11), MethodC(5)); return 0; } }
}

namespace P19
{
	class Program {  static int MethodB<T>(T foo) { return 2; } static int MethodB<K, V>((K key, V value) foo) { return 3; }
		public static int RunAll() { Console.WriteLine("{} {}", MethodB(11), MethodB((1, "B"))); return 0; } }
}

namespace P20
{
	class Program { static int MethodD<T>(ref T[] x) { return 1; } 
		public static int RunAll() { int[] a = null; return MethodD(ref a) == 1 ? 0 : 1; } }
}

namespace P21
{
	class Program { static int MethodD<T>(ref T[][] x) { return 1; } 
		public static int RunAll() { int[][] a = null; return MethodD(ref a) == 1 ? 0 : 1; } }
}

namespace P22
{
	class Program { static int MethodD<T>(T[][] x) { return 1; } 
		public static int RunAll() { int[][] a = null; return MethodD(a) == 1 ? 0 : 1; } }
}

namespace P23
{
	interface I { void M(); }
	class L64<T> where T : I { public T mV; }
	class K64<T> : L64<T> where T : I { }
	class C : I { public void M() { } }  class Program { static void F<T>(T t) where T : I { t.M(); } static void G<T>(T t) where T : C { F(t); F<T>(t); let l = scope K64<T>(); }
		public static int RunAll() { G<C>(scope C()); return 0; } }
}

namespace P24
{
	interface I { void M(); }
	interface J : I { }
	class L65<T> where T : I { public T mV; }
	class Program { static void F<T>(T t) where T : I { t.M(); } static void G<T>(T t) where T : J { F(t); F<T>(t); let l = scope L65<T>(); }
		public static int RunAll() { return 0; } }
}

namespace P25
{
	enum E { A, B }
	interface D { void X(); }
	class C : D { public void X() {} }
	class Program { static int MethodA<T>(T v) where T : var => 1; static int MethodA<T>(T v) where T : struct => 2; static int MethodA<T>(T v) where T : enum => 3; static int MethodA<T>(T v) where T : interface => 4;
		public static int RunAll() { D d = null; return MethodA("") == 1 && MethodA(1.2f) == 2 && MethodA(E.A) == 3 && MethodA(d) == 4 ? 0 : 1; } }
}

namespace P26
{
	class A {}
	class B : A {}
	class Program { static void G<T, U>() where T : U { }
		public static int RunAll() { bool b = [IgnoreErrors(true)] { G<A, B>(); true } == false; G<B, A>(); return b ? 0 : 1; } }
}

namespace P27
{
	class A {}
	class B : A {}
	class Program { static void G<T, U>() where T : U { }
		public static int RunAll() { bool b = [IgnoreErrors(true)] { G<B, A>(); true } == false; G<B, A>(); return b ? 1 : 0; } }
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
		return 0;
	}
}
