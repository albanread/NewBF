// expect: 0
// enumerators as arguments, by reference and taken apart; what an event says of itself
using System.Collections;
using System;

namespace P1
{
	class W { List<String> mK = new .() ~ DeleteContainerAndItems!(_); public int F() { mK.Add(new String("ab")); int n = 0; for (var k in mK.Reversed) n += k.Length; return n - 2; } } class Program { public static int RunAll() { return scope W().F(); } }
}

namespace P2
{
	class W { public List<W> mK = new .() ~ delete _; public int F() { int n = 1; for (var k in mK.Reversed) if (k.F() > 0) n++; return n; } } class Program { public static int RunAll() { return scope W().F() - 1; } }
}

namespace P3
{
	class Program { static int Sum(IEnumerator<int> e) { int s = 0; for (var x in e) s += x; return s; } public static int RunAll() { let l = scope List<int>() { 1, 2 }; return Sum(l.GetEnumerator()) - 3; } }
}

namespace P4
{
	class Program { static int Sum<E>(E e) where E : IEnumerator<int> { int s = 0; for (var x in e) s += x; return s; } public static int RunAll() { let l = scope List<int>() { 1, 2 }; return Sum(l.GetEnumerator()) - 3; } }
}

namespace P5
{
	class Program { public static int RunAll() { let l = scope List<StringView>(); l.AddRange("a b c".Split(' ')); return l.Count - 3; } }
}

namespace P6
{
	class Program { static int Sum(IEnumerable<int> e) { int s = 0; for (var x in e) s += x; return s; } public static int RunAll() { let l = scope List<int>() { 1, 2 }; return Sum(l) - 3; } }
}

namespace P7
{
	class Program { public static int RunAll() { let d = scope Dictionary<int, int>(); d[1] = 2; for (var kv in ref d) { *kv.valueRef += 10; } return d[1] - 12; } }
}

namespace P8
{
	class Program { public static int RunAll() { let d = scope Dictionary<int, int>(); d[1] = 2; for (var (k, v) in ref d) { *v += 10; } return d[1] - 12; } }
}

namespace P9
{
	class Program { public static int RunAll() { let d = scope Dictionary<int, int>(); d[1] = 2; for (let (k, v) in ref d) { *v += 10; } return d[1] - 12; } }
}

namespace P10
{
	class Program { public static int RunAll() { let d = scope Dictionary<int, int>(); d[1] = 2; for (var v in ref d.Values) { v += 10; } return d[1] - 12; } }
}

namespace P11
{
	class Program { public Event<delegate void()> E ~ _.Dispose(); public static int RunAll() { let p = scope Program(); int n = p.E.HasListeners ? 1 : 0; p.E.Add(new () => {}); if (!p.E.HasListeners) return 2; return n; } }
}

namespace P12
{
	class Program { struct P { public int x; public void I() mut { x++; } } public static int RunAll() { let d = scope Dictionary<int, P>(); d[1] = default; d[2] = default; for (var v in ref d.Values) { v.x += 10; v.I(); } int s = 0; for (let v in d.Values) s += v.x; return s - 22; } }
}

namespace P13
{
	class Program { public static int RunAll() { let d = scope Dictionary<String, List<int>>(); d["a"] = scope .() { 1 }; for (var v in ref d.Values) { v.Add(2); v = scope:: .() { 5 }; } return d["a"][0] - 5; } }
}

namespace P14
{
	interface INext<T> { Result<T> Nxt() mut; } struct En : INext<int> { int mI; public Result<int> Nxt() mut { if (mI >= 3) return .Err; return mI++; } } class Program { static int Sum(INext<int> e) { int s = 0; while (e.Nxt() case .Ok(let v)) s += v; return s; } public static int RunAll() { En e = default; return Sum(e) - 3; } }
}

namespace P15
{
	interface INext { Result<int> Nxt() mut; } struct En : INext { int mI; public Result<int> Nxt() mut { if (mI >= 3) return .Err; return mI++; } } class Program { static int Sum(INext e) { int s = 0; while (e.Nxt() case .Ok(let v)) s += v; return s; } public static int RunAll() { En e = default; return Sum(e) - 3; } }
}

namespace P16
{
	struct En : IEnumerator<int> { int mI; public Result<int> GetNext() mut { if (mI >= 3) return .Err; return mI++; } } class Program { static int Sum(IEnumerator<int> e) { int s = 0; for (let v in e) s += v; return s; } public static int RunAll() { En e = default; return Sum(e) - 3; } }
}

namespace P17
{
	class Program { static IEnumerator<int> Get(List<int> l) { return new box l.GetEnumerator(); } public static int RunAll() { return 0; } }
}

namespace P18
{
	class Program { public static int RunAll() { let d = scope Dictionary<String, int>(); d["a"] = 1; d["b"] = 2; let k = scope List<String>(d.Keys); let v = new List<int>(d.Values); defer delete v; let w = scope List<StringView>("a b c".Split(' ')); let x = scope List<int>(v.GetEnumerator()); let y = scope List<int>(scope int[](4, 5)); List<int> z = scope .(w.Count); let q = scope List<int>(3); return k.Count + v[0] + v[1] + w.Count + x.Count + y[1] + z.Count + q.Count - 15; } }
}

namespace P19
{
	class Program { static void Show(IEnumerator<StringView> e, String o) { for (let s in e) o.Append(s); } static IEnumerator<int> Evens(List<int> l) { return new box l.GetEnumerator(); } public static int RunAll() { let o = scope String(); Show("a b".Split(' '), o); let l = scope List<int>() { 1, 2 }; let e = Evens(l); int s = 0; for (let x in e) s += x; delete e; return (o == "ab" ? 0 : 1) + s - 3; } }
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
		return 0;
	}
}
