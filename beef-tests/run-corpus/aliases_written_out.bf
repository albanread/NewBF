// expect: 0
// typealiases of generic types, delegates, tuples and arrays, in types and namespaces
using System.Collections;
using System;

namespace P1
{
	class Program { typealias Map = Dictionary<StringView, int>; public static int RunAll() { Map m = scope .(); m["a"] = 1; return m.Count - 1; } }
}

namespace P2
{
	class Program { typealias Map = Dictionary<StringView, List<int>>; public static int RunAll() { Map m = scope .(); m["a"] = null; return m.Count - 1; } }
}

namespace P3
{
	class Program { typealias Map = Dictionary<StringView, List<int>>; static int F(Map m) { if (m.TryAdd("k", ?, let l)) *l = null; return m.Count; } public static int RunAll() { Map m = scope .(); return F(m) - 1; } }
}

namespace P4
{
	class Program { static int Over(int a) => 1; static int Over(float a) => 2; static int Over(char8 a) => 6; public static int RunAll() { int8 b = 3; return Over(b) - 1; } }
}

namespace P5
{
	class Program { static int Over(int a) => 1; static int Over(float a) => 2; public static int RunAll() { int8 b = 3; return Over(b) - 1; } }
}

namespace P6
{
	class Program { static int Len(Object o) { if (let s = o as String) return s.Length; return -1; } public static int RunAll() { return Len("abc") - 3 + Len(null) + 1; } }
}

namespace P7
{
	class Program { static int Over(int a) => 1; static int Over(Object a) => 4; public static int RunAll() { int8 b = 3; return Over(1) - 1 + Over(b) - 1; } }
}

namespace P8
{
	class Program { class Node { public append String mS = .(16); public this(int x) { mS.Append(x); } } public static int RunAll() { let n = new Node(42); defer delete n; return n.mS == "42" ? 0 : 1; } }
}

namespace P9
{
	class Program { public static int RunAll() { let buf = scope uint8[16]*; buf[3] = 7; return buf[3] - 7; } }
}

namespace P10
{
	class Program { public static int RunAll() { let buf = scope int[4](1, 2, ); return buf[1] - 2 + buf[3]; } }
}

namespace P11
{
	class Program { public static int RunAll() { let s = scope String(64); s.Append("a", "!"); return s.Length - 2; } }
}

namespace P12
{
	typealias Map = Dictionary<StringView, List<int>>; class Program { public static int RunAll() { Map m = scope .(); m["a"] = null; return m.Count - 1; } }
}

namespace P13
{
	class Q { public typealias Map = Dictionary<StringView, int>; typealias IntP = int*; typealias Op = delegate int(int); typealias Pair = (int a, int b); typealias Arr = int[]; public static int F() { Map m = scope .(); Op o = scope (x) => x; Pair p = (1, 2); Arr a = scope int[2]; int n = 4; IntP q = &n; return m.Count + o(1) + p.b + a.Count + *q; } } class Program { public static int RunAll() { Q.Map m = scope .(); m["a"] = 1; return m.Count - 1 + Q.F() - 9; } }
}

namespace P14
{
	class Q<T> { typealias L = List<T>; L mL = new .() ~ delete _; public int F(T t) { mL.Add(t); L k = mL; return k.Count; } } class Program { public static int RunAll() { let q = scope Q<int>(); return q.F(1) - 1; } }
}

namespace P15
{
	typealias Map = Dictionary<StringView, List<int>>; namespace A { typealias Num = int32; class P { public static int F() { Num n = 3; return n; } } } namespace B { typealias Num = String; class P { public static int F() { Num n = "ab"; return n.Length; } } } class Program { typealias Kids = List<Map>; public static int RunAll() { let m = new Map(); m["a"] = scope .(); delete m; let k = scope Kids(); k.Add(scope Map()); let t = scope List<Map>(); Object o = m; let c = typeof(Map) == typeof(Dictionary<StringView, List<int>>); return k.Count + t.Count - 1 + A.P.F() + B.P.F() - 5 + (c ? 0 : 1); } }
}

namespace P16
{
	class Outer { public typealias Cb = delegate void(int n); public typealias Pair<T> = (T a, T b); public Cb mCb ~ delete _; public void Set(Cb c) { delete mCb; mCb = c; } public void Go() => mCb?.Invoke(3); } class Program { static int sN; public static int RunAll() { let o = scope Outer(); o.Set(new (n) => { sN += n; }); o.Go(); Outer.Pair<int> p = (1, 2); Outer.Cb f = scope (n) => { sN *= n; }; f(p.b); return sN - 6; } }
}

namespace P17
{
	namespace P5 { class Q { public static int Sum<E>(E e) where E : IEnumerator<int> { int s = 0; for (var x in e) s += x; return s; } public static int R() { let l = scope List<int>() { 1, 2 }; return Sum(l.GetEnumerator()) - 3; } } } namespace P6 { interface INext { Result<int> Nxt() mut; } struct En : INext { int mI; public Result<int> Nxt() mut { if (mI >= 3) return .Err; return mI++; } } class Q { static int Sum(INext e) { int s = 0; while (e.Nxt() case .Ok(let v)) s += v; return s; } public static int R() { En e = default; return Sum(e) - 3; } } } class Program { public static int RunAll() { return P5.Q.R() + P6.Q.R(); } }
}

namespace P18
{
	class Q { public static int Sum<E>(E e) where E : IEnumerator<int> { int s = 0; for (var x in e) s += x; return s; } public static int R() { let l = scope List<int>() { 1, 2 }; return Sum(l.GetEnumerator()) - 3; } } interface INext { Result<int> Nxt() mut; } struct En : INext { int mI; public Result<int> Nxt() mut { if (mI >= 3) return .Err; return mI++; } } class Q2 { static int Sum(INext e) { int s = 0; while (e.Nxt() case .Ok(let v)) s += v; return s; } public static int R() { En e = default; return Sum(e) - 3; } } class Program { public static int RunAll() { return Q.R() + Q2.R(); } }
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
