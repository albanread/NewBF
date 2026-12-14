// expect: 0
// a T[] that generic code gives, keeps or frees: its block begins before its first element
using System.Collections;
using System;

namespace P1
{
	class Program { static U Fold<T, U>(Span<T> s, U z, delegate U(U, T) f) { var a = z; for (let v in s) a = f(a, v); return a; } public static int RunAll() { int[3] e = .(1, 2, 3); let t = Fold<int, String>(e, scope .(), scope (o, v) => o..AppendF("{},", v)); return (t == "1,2,3," ? 0 : 1); } }
}

namespace P2
{
	class Program { static U Fold<T, U>(Span<T> s, U z, delegate U(U, T) f) { var a = z; for (let v in s) a = f(a, v); return a; } public static int RunAll() { int[] e = new .(1, 2, 3); let s = Fold<int, int>(e, 0, scope (x, y) => x + y); delete e; return s - 6; } }
}

namespace P3
{
	class Program { static T[] F<T>(Span<T> s) { let l = scope List<T>(); for (let v in s) l.Add(v); let r = new T[l.Count]; l.CopyTo(r); return r; } public static int RunAll() { int[6] a = .(1, 2, 3, 4, 5, 6); let e = F<int>(a); int n = e.Count; delete e; return n - 6; } }
}

namespace P4
{
	class Program { static T[] F<T>() { return new T[3]; } public static int RunAll() { let e = F<int>(); delete e; return 0; } }
}

namespace P5
{
	class Program { static int[] F() { return new int[3]; } public static int RunAll() { let e = F(); delete e; return 0; } }
}

namespace P6
{
	class Program { static T[] F<T>(T v) { return new T[3]; } public static int RunAll() { let e = F(3); delete e; return 0; } }
}

namespace P7
{
	class P2<T> { public static T[] F() { return new T[3]; } public T[] G() { return new T[3]; } } class Program { public static int RunAll() { let e = P2<int>.F(); delete e; let p = scope P2<int>(); let g = p.G(); delete g; delete p.G(); var h = p.G(); DeleteAndNullify!(h); return 0; } }
}

namespace P8
{
	class Program { static List<T[]> F<T>(T v) { return new .() { new T[3], new T[2] }; } public static int RunAll() { let e = F(3); DeleteContainerAndItems!(e); (int[] a, int b) t = (new int[2], 1); delete t.a; var u = t; u.a = new int[3]; defer delete u.a; return 0; } }
}

namespace P9
{
	class Program { static List<T[]> F<T>(T v) { return new .() { new T[3], new T[2] }; } public static int RunAll() { let e = F(3); DeleteContainerAndItems!(e); return 0; } }
}

namespace P10
{
	class Program { public static int RunAll() { List<int[]> e = new .() { new int[2] }; for (let a in e) delete a; delete e; return 0; } }
}

namespace P11
{
	class Program { public static int RunAll() { List<int[]> e = new .() { new int[2] }; DeleteContainerAndItems!(e); return 0; } }
}

namespace P12
{
	class Program { public static int RunAll() { (int[] a, int b) t = (new int[2], 1); delete t.a; return 0; } }
}

namespace P13
{
	class Program { public static int RunAll() { (int[] a, int b) t = (new int[2], 1); delete t.a; var u = t; u.a = new int[3]; defer delete u.a; return 0; } }
}

namespace P14
{
	class Program { public static int RunAll() { Dictionary<int, int[]> d = new .(); d[1] = new int[2]; for (let kv in d) delete kv.value; delete d; d = new .(); d[1] = new int[4]; DeleteDictionaryAndValues!(d); d = new .(); d[1] = new int[3]; for (let (k, v) in d) delete v; for (let v in d.Values) if (v == null) Console.Write("no"); delete d; return 0; } }
}

namespace P15
{
	class Program { public static int RunAll() { int[][] d = new int[2][]; d[0] = new int[3]; d[1] = new int[1]; for (let r in d) delete r; delete d; int[][] e = new .(new .(1, 2), new .(3)); DeleteContainerAndItems!(e); return 0; } }
}

namespace P16
{
	class G<T> { List<T> mL = new .() ~ DeleteContainerAndItems!(_); public void A(T t) => mL.Add(t); } class Program { public static int RunAll() { let g = scope G<int[]>(); g.A(new int[4]); let h = scope G<String>(); h.A(new String("a")); return 0; } }
}

namespace P17
{
	class G<T> { List<T> mL = new .() ~ DeleteContainerAndItems!(_); public void A(T t) => mL.Add(t); public void Drop() { delete mL.PopBack(); } public void First() { let t = mL[0]; mL.RemoveAt(0); delete t; } } class Program { public static int RunAll() { let g = scope G<int[]>(); g.A(new int[4]); g.A(new int[2]); g.A(new int[2]); g.Drop(); g.First(); let h = scope G<String>(); h.A(new String("a")); h.A(new String("b")); h.Drop(); return 0; } }
}

namespace P18
{
	class Program { static void Free<T>(T v) where T : delete { delete v; } static void Free2<T>(List<T> v) where T : delete { for (let x in v) delete x; v.Clear(); } public static int RunAll() { Free(new int[4]); Free(new String("b")); Free2(scope List<int[]>() { new int[2], new int[3] }); Free2(scope List<String>() { new String("a") }); return 0; } }
}

namespace P19
{
	class Program { struct S { public int a; } public static int RunAll() { let l = new List<S*>() { new S(), new S() }; DeleteContainerAndItems!(l); let m = new List<int[]>() { new int[2] }; DeleteContainerAndItems!(m); return 0; } }
}

namespace P20
{
	class Program { struct S { public int a; } public static int RunAll() { let l = new List<S*>() { new S(), new S() }; delete l; let m = new List<int[]>() { new int[2] }; DeleteContainerAndItems!(m); return 0; } }
}

namespace P21
{
	class Program { struct S { public int a; } public static int RunAll() { let l = new List<S*>() { new S(), new S() }; DeleteContainerAndItems!(l); let m = new List<int[]>() { new int[2] }; delete m; return 0; } }
}

namespace P22
{
	class Program { struct S { public int a; } public static int RunAll() { let l = new List<S*>() { new S(), new S() }; for (let x in l) delete x; let m = new List<int[]>() { new int[2] }; for (let x in m) delete x; return 0; } }
}

namespace P23
{
	class Program { struct S { public int a; } public static int RunAll() { let l = new List<S*>() { new S(), new S() }; for (let x in l) delete x; let m = new List<int[]>() { new int[2] }; for (let y in m) delete y; return 0; } }
}

namespace P24
{
	class G<T> { List<T> mL = new .() ~ delete _; public void A(T t) => mL.Add(t); public void First() { let t = mL[0]; mL.RemoveAt(0); delete t; } } class Program { public static int RunAll() { let g = scope G<int[]>(); g.A(new int[4]); g.First(); return 0; } }
}

namespace P25
{
	class G<T> { List<T> mL = new .() ~ delete _; public void A(T t) => mL.Add(t); public void First() { T t = mL[0]; mL.RemoveAt(0); delete t; } } class Program { public static int RunAll() { let g = scope G<int[]>(); g.A(new int[4]); g.First(); return 0; } }
}

namespace P26
{
	class G<T> { List<T> mL = new .() ~ delete _; public void A(T t) => mL.Add(t); public void First() { delete mL.PopBack(); } } class Program { public static int RunAll() { G<int[]> g = scope G<int[]>(); g.A(new int[4]); g.First(); return 0; } }
}

namespace P27
{
	class G<T> { List<T> mL = new .() ~ delete _; public void A(T t) => mL.Add(t); public void First() { for (let t in mL) delete t; } } class Program { public static int RunAll() { G<int[]> g = scope G<int[]>(); g.A(new int[4]); g.First(); return 0; } }
}

namespace P28
{
	class G<T> { T mT ~ delete _; public void A(T t) { mT = t; } } class Program { public static int RunAll() { G<int[]> g = scope G<int[]>(); g.A(new int[4]); return 0; } }
}

namespace P29
{
	class G<T> { List<T> mL = new .() ~ DeleteContainerAndItems!(_); public void A(T t) => mL.Add(t); } class Program { public static int RunAll() { let g = scope G<int[]>(); g.A(new int[4]); return 0; } }
}

namespace P30
{
	class G<T> { List<T> mL = new .() ~ { for (let x in _) delete x; delete _; }; public void A(T t) => mL.Add(t); } class Program { public static int RunAll() { let g = scope G<int[]>(); g.A(new int[4]); return 0; } }
}

namespace P31
{
	class G<T> { List<T> mL = new .(); public ~this() { DeleteContainerAndItems!(mL); } public void A(T t) => mL.Add(t); } class Program { public static int RunAll() { let g = scope G<int[]>(); g.A(new int[4]); return 0; } }
}

namespace P32
{
	class G<T> { List<T> mL = new .(); public void D() { let l = mL; DeleteContainerAndItems!(l); } public void A(T t) => mL.Add(t); } class Program { public static int RunAll() { let g = scope G<int[]>(); g.A(new int[4]); g.D(); return 0; } }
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
		return 0;
	}
}
