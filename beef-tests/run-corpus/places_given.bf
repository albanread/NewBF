// expect: 0
// N40: what a method or an indexer gives by `ref` is changed itself, also where an argument converts; `out` of a method named as a corlib one.
using System.Collections;
using System;

namespace P1
{
	struct S { public int x; } class Inv { List<S> mI = new .() ~ delete _; public this() { mI.Add(.() { x = 1 }); } public ref S F() { for (var i in ref mI) if (i.x == 1) return ref i; Runtime.FatalError("none"); } public ref S G() { return ref mI[0]; } public int T => mI[0].x; } class Program { public static int RunAll() { let v = scope Inv(); v.F().x = 4; return v.T - 4; } }
}

namespace P2
{
	struct S { public int x; } class Inv { List<S> mI = new .() ~ delete _; public this() { mI.Add(.() { x = 1 }); } public ref S F() { for (var i in ref mI) if (i.x == 1) return ref i; Runtime.FatalError("none"); } public ref S G() { return ref mI[0]; } public int T => mI[0].x; } class Program { public static int RunAll() { let v = scope Inv(); v.G().x = 4; return v.T - 4; } }
}

namespace P3
{
	struct S { public int x; } class Inv { public S[2] mI; public this() { mI[0].x = 1; } public ref S F() { for (var i in ref mI) if (i.x == 1) return ref i; Runtime.FatalError("none"); } public int T => mI[0].x; } class Program { public static int RunAll() { let v = scope Inv(); v.F().x = 4; return v.T - 4; } }
}

namespace P4
{
	struct S { public int x; } class Program { static ref S F(ref S a) { return ref a; } static ref int G(ref S a) { return ref a.x; } public static int RunAll() { S s = .(); F(ref s).x = 4; G(ref s) += 3; ref int k = ref G(ref s); k++; return s.x - 8; } }
}

namespace P5
{
	class Program { static int Parse(StringView s, out int rest) { rest = 3; return 1; } public static int RunAll() { return Parse("5x", ?) - 1; } }
}

namespace P6
{
	class Program { static bool TryGet(int k, out String v) { if (k == 1) { v = "one"; return true; } v = null; return false; } public static int RunAll() { if (TryGet(2, let s)) return 2; if (!TryGet(1, var t) || t != "one") return 3; return 0; } }
}

namespace P7
{
	class Program { static int Parse(StringView s, out int rest) { rest = 3; return 1; } public static int RunAll() { return Parse("5x", let q) - 1; } }
}

namespace P8
{
	class Program { static int Parse(int s, out int rest) { rest = 3; return 1; } public static int RunAll() { return Parse(5, let q) - 1; } }
}

namespace P9
{
	class Program { static int Parse(int s, out int rest) { rest = 3; return 1; } public static int RunAll() { int k = Parse(5, let q); return q - 3; } }
}

namespace P10
{
	class Program { static int Parse(int s, out int rest) { rest = 3; return 1; } public static int RunAll() { Parse(5, let q); return q - 3; } }
}

namespace P11
{
	class Program { static int Parse(int s, out int rest) { rest = 3; return 1; } public static int RunAll() { int k; k = Parse(5, let q) + q; return k - 4; } }
}

namespace P12
{
	class Program { static int Parse(int s, out int rest) { rest = 3; return 1; } static int Id(int n) => n; public static int RunAll() { int k = Id(Parse(5, let q)) + q; while (Parse(5, let z) == 2) {} return k - 4; } }
}

namespace P13
{
	class Inv { public struct Item { public StringView mName; public int mQty; } List<Item> mItems = new .() ~ delete _; public void Add(StringView n, int q) { mItems.Add(.() { mName = n, mQty = q }); } public int T => mItems[0].mQty; public ref Item Find(StringView n) { for (var i in ref mItems) if (i.mName == n) return ref i; Runtime.FatalError("none"); } } class Program { public static int RunAll() { let v = scope Inv(); v.Add("a", 2); v.Find("a").mQty = 4; return v.T - 4; } }
}

namespace P14
{
	class Inv { public struct Item { public int mQty; } List<Item> mItems = new .() ~ delete _; public void Add(int q) { mItems.Add(.() { mQty = q }); } public int T => mItems[0].mQty; public ref Item Find(StringView n) { for (var i in ref mItems) return ref i; Runtime.FatalError("none"); } } class Program { public static int RunAll() { let v = scope Inv(); v.Add(2); v.Find("a").mQty = 4; return v.T - 4; } }
}

namespace P15
{
	class Program { static int Pa(int s, out int rest) { rest = 3; return 1; } public static int RunAll() { Pa(5, let q); return q - 3; } }
}

namespace P16
{
	class Program { static int Pa(int s, out int rest) { rest = 3; return 1; } public static int RunAll() { int k = Pa(5, let q); return q - 3; } }
}

namespace P17
{
	class Program { static int Parse(int s, out int rest) { rest = 3; return 1; } public static int RunAll() { if (Parse(5, let q) == 1) return q - 3; return 9; } }
}

namespace P18
{
	class Program { static bool Pa(int s, out int rest) { rest = 3; return true; } public static int RunAll() { Pa(5, let q); return q - 3; } }
}

namespace P19
{
	class Program { static bool Pa(int s, out int rest) { rest = 3; return true; } public static int RunAll() { let b = Pa(5, let q); return q - 3; } }
}

namespace P20
{
	class Inv { public struct Item { public int mQty; } List<Item> mItems = new .() ~ delete _; public void Add(int q) { mItems.Add(.() { mQty = q }); } public int T => mItems[0].mQty; public ref Item Fi(int n) { for (var i in ref mItems) return ref i; Runtime.FatalError("none"); } } class Program { public static int RunAll() { let v = scope Inv(); v.Add(2); v.Fi(1).mQty = 4; return v.T - 4; } }
}

namespace P21
{
	class Inv { public struct Item { public int mQty; } List<Item> mItems = new .() ~ delete _; public void Add(int q) { mItems.Add(.() { mQty = q }); } public int T => mItems[0].mQty; public ref Item Fi() { for (var i in ref mItems) return ref i; Runtime.FatalError("none"); } } class Program { public static int RunAll() { let v = scope Inv(); v.Add(2); v.Fi().mQty = 4; return v.T - 4; } }
}

namespace P22
{
	class Program { struct S { public int mQ; } static S sS; static ref S F(int n) => ref sS; public static int RunAll() { F(1).mQ = 4; return sS.mQ - 4; } }
}

namespace P23
{
	class Program { struct S { public int mQ; } static S sS; ref S F(int n) => ref sS; public static int RunAll() { let p = scope Program(); p.F(1).mQ = 4; return sS.mQ - 4; } }
}

namespace P24
{
	struct S { public int x; } class D { S[2] mA; public ref S this[StringView k] => ref mA[k == "a" ? 0 : 1]; } class Program { public static int RunAll() { let d = scope D(); d["b"].x = 4; d["b"].x++; return d["b"].x - 5 + d["a"].x; } }
}

namespace P25
{
	struct S { public int x; } class D { S[2] mA; public ref S At(StringView k, int8 z = 1) => ref mA[k == "a" ? 0 : 1]; } class Program { public static int RunAll() { let d = scope D(); d.At("b", 1).x = 4; d.At("b", 2).x++; return d.At("b", 1).x - 5 + d.At("a", 1).x; } }
}

namespace P26
{
	class A { int[4] mV; public ref int At(int i) { return ref mV[i]; } public ref int First() { return ref At(0); } public ref int Last => ref At(3); } class B { public int At(int i) => i; public int First() => 1; public int Last => 2; } class Program { public static int RunAll() { let a = scope A(); a.First() = 3; a.Last = 5; a.At(1) += 2; a.First()++; let b = scope B(); return a.At(0) - 4 + a.At(3) - 5 + a.At(1) - 2 + b.At(1) + b.First() + b.Last - 4; } }
}

namespace P27
{
	class A { int[4] mV; public ref int At(int i) { return ref mV[i]; } public ref int First() { return ref At(0); } public ref int Last => ref At(3); } class Program { public static int RunAll() { let a = scope A(); a.First() = 3; a.Last = 5; a.At(1) += 2; a.First()++; return a.At(0) - 4 + a.At(3) - 5 + a.At(1) - 2; } }
}

namespace P28
{
	class A { int[4] mV; public ref int At(int i) { return ref mV[i]; } public ref int First() { return ref At(0); } } class B { public int First() => 1; } class Program { public static int RunAll() { let a = scope A(); a.First() = 3; a.First()++; let b = scope B(); return a.At(0) - 4 + b.First() - 1; } }
}

namespace P29
{
	class A { int[4] mV; public ref int At(int i) { return ref mV[i]; } public ref int First() { return ref At(0); } } class B { public int At(int i) => 1; } class Program { public static int RunAll() { let a = scope A(); a.First() = 3; a.First()++; let b = scope B(); return a.At(0) - 4 + b.At(0) - 1; } }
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
		return 0;
	}
}
