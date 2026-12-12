// expect: 0
// N40: inherited generic methods; lambdas as elements, fields and arguments; text and collections of the corlib; out let.
using System.Collections;
using System;

namespace P1
{
	class Node { public int mId; public T Put<T>(T kid) where T : Node { return kid; } }
	class Gr : Node {}
	class Program {
		public static int RunAll() { let g = scope Gr(); let h = g.Put<Node>(scope Node()); return 0; } }
}

namespace P2
{
	class Node { public int mId; public T Put<T>(T kid) { return kid; } }
	class Gr : Node {}
	class Program {
		public static int RunAll() { let g = scope Gr(); let h = g.Put(5); return h-5; } }
}

namespace P3
{
	class Node { public int mId; public T Put<T>(T kid) { return kid; } }
	class Gr : Node {}
	class Program {
		public static int RunAll() { let g = scope Gr(); let k = scope Node(); let h = g.Put(k); return 0; } }
}

namespace P4
{
	class Node { public int mId; public T Put<T>(T kid) { return kid; } }
	class Gr : Node { public int F() => Put(5); }
	class Program {
		public static int RunAll() { let g = scope Gr(); return g.F() - 5; } }
}

namespace P5
{
	class Node<A> { public int mId; public T Put<T>(T kid) { return kid; } }
	class Gr : Node<int> {}
	class H : Gr { public int F() { return Put(3); } }
	class Program {
		public static int RunAll() { let g = scope H(); let h = g.Put(5); return h-5 + g.F() - 3; } }
}

namespace P6
{
	class Program { static delegate int(int) Adder(int k) => new (n) => n + k;
		public static int RunAll() { let a = Adder(7); let r = a(1); delete a; return r - 8; } }
}

namespace P7
{
	function int Un7(int a);
	class Program { static int Neg(int a) => -a;
		public static int RunAll() { Un7[2] tab = .(=> Neg, (n) => n + 1); int t = 0; for (let f in tab) t += f(3); return t - 1; } }
}

namespace P8
{
	delegate int Un8(int a);
	class Program { static int Neg(int a) => -a;
		public static int RunAll() { int k = 1; Un8[2] tab = .(scope => Neg, scope (n) => n + k); int t = 0; for (let f in tab) t += f(3); return t - 1; } }
}

namespace P9
{
	delegate int Un9(int a);
	class Program { static int Neg(int a) => -a;
		public static int RunAll() { int k = 1; Un9[2] tab = default; tab[0] = scope (n) => n + k; tab[1] = scope (n) => n - k; return tab[0](4) + tab[1](3) - 7; } }
}

namespace P10
{
	class Program {
		public static int RunAll() { int k = 1; let tab = scope List<delegate int(int)>(); tab.Add(scope (n) => n + k); tab.Add(scope (n) => n - k); tab[0] = scope (n) => n * 2; return tab[0](4) + tab[1](3) - 10; } }
}

namespace P11
{
	class Program {
		public static int RunAll() { int k = 1; let d = scope Dictionary<int, delegate int(int)>(); d[3] = scope (n) => n + k; d.Add(4, scope (n) => n - k); return d[3](4) + d[4](3) - 7; } }
}

namespace P12
{
	class Program {
		public static int RunAll() { bool c = true; int k = 1; delegate int(int) f = c ? scope (n) => n + k : scope (n) => n - k; f = !c ? (scope (n) => n + k) : (scope (n) => n - k); return f(3) - 2; } }
}

namespace P13
{
	class Program {
		public static int RunAll() { (int id, function int(int) f) p = (1, (n) => n + 1); let l = scope List<(StringView name, function int(int) f)>() { ("a", (n) => n + 5) }; l.Add(("b", (n) => n * 3)); return p.f(1) + l[0].f(1) + l[1].f(2) - 14; } }
}

namespace P14
{
	struct Cmd { public StringView mName; public function int(int) mF; public this(StringView n, function int(int) f) { mName = n; mF = f; } }
	class Program { static Cmd[2] sAll = .(.("a", (n) => n + 1), .("b", (n) => n * 2));
		public static int RunAll() { int t = 0; for (let c in sAll) t += c.mF(3); Cmd e = .() { mName = "x", mF = (n) => n - 1 }; return t + e.mF(1) - 10; } }
}

namespace P15
{
	class Program { static delegate int(int) sF; static function int(int) sG = (n) => n + 1; static delegate int(int) P { get; set; }
		public static int RunAll() { sF = new (n) => n + 2; P = sF; int r = sF(1) + sG(1) + P(2); delete sF; return r - 9; } }
}

namespace P16
{
	class Program { static int Run(delegate int(int) f = null) => f == null ? 0 : f(2); static T Map<T>(int n, delegate T(int) f) => f(n);
		public static int RunAll() { return Run() + Run(scope (n) => n * 2) + Map<int>(2, scope (n) => { if (n > 1) return 5; return 6; }) + (int)Map(3, scope (n) => (float)n) - 12; } }
}

namespace P17
{
	class Program {
		public static int RunAll() { let s = scope String("a,b;;c"); int n = 0; for (let p in s.Split(',')) n++; for (let p in s.Split(',', ';')) n += 10; for (let p in s.Split(";;")) n += 100; for (let p in s.Split(';', .RemoveEmptyEntries)) n += 1000; for (let p in s.Split(',', 1)) n += p.Length * 10000; var e = s.Split(','); if (e.GetNext() case .Ok(let v)) n += (v == "a") ? 0 : 5; if (e.GetNext().Value != "b;;c" || e.HasMore) n = 0; if (n != 2 + 40 + 200 + 2000 + 60000) { Console.WriteLine(n); return 1; } s.Replace(';', '.'); if (s != "a,b..c" || s.Substring(2, 1) != "b" || s.Substring(5) != "c") return 2; return 0; } }
}

namespace P18
{
	class Program {
		public static int RunAll() { let s = scope String(); for (let c in "héé€x".DecodedChars) s.AppendF("{},", (int)c); if (s != "104,233,233,8364,120,") { Console.WriteLine(s); return 1; } s.Clear(); s.Join("+", "1", "2", "3"); let l = scope List<String>() { "x", "y" }; s.Join("/", l.GetEnumerator()); s.Join("|", l); if (s != "1+2+3x/yx|y") { Console.WriteLine(s); return 2; } s.Clear(); "a\"b\n".Quote(s); if (s != "\"a\\\"b\\n\"") { Console.WriteLine(s); return 3; } let t = scope String(); if (s.Unquote(t) case .Err) return 4; if (t != "a\"b\n") return 5; t.Set("ab"); t.PadRight(4, '.'); t.PadLeft(6); if (t != "  ab..") return 6; if (!" \t".IsWhiteSpace || t.IsWhiteSpace || t.IndexOfAny(scope char8[]('.', 'b')) != 3) return 7; return 0; } }
}

namespace P19
{
	class Program { class D : IDisposable { public int mN; public void Dispose() { mN = -1; } }
		public static int RunAll() { let l = scope List<int>() { 5, 1, 3, 3 }; if (l.FindIndex(scope (x) => x == 3) != 2 || l.LastIndexOf(3) != 3) return 1; if (l.RemoveAll(scope (x) => x == 3) != 2 || l.Count != 2) return 2; l.AddFront(9); l.Resize(5, 7); if (l[0] != 9 || l[4] != 7) return 3; int[] a = scope int[5]; l.CopyTo(a); if (a[1] != 5) return 4; l.Sort(); if (l.BinarySearch(7) < 0 || l.BinarySearch(2) != ~1) return 5; int sum = 0; for (let v in l.GetRange(1, 2)) sum += v; if (sum != 12) return 6; if (l.GetAndRemove(9) case .Err) return 7; l.SetAll(0); if (l[2] != 0) return 8; let o = scope List<D>() { new D() }; o.ClearAndDeleteItems(); l.Capacity = 100; return l.Capacity >= 100 ? 0 : 10; } }
}

namespace P20
{
	class Program {
		public static int RunAll() { let d = scope Dictionary<String, int>() { ("a", 1), ("b", 2) }; if (d.GetValue("a") case .Ok(let v)) { if (v != 1) return 1; } if (d.GetValue("z") case .Ok) return 2; if (!d.ContainsValue(2) || d.ContainsValue(3)) return 3; if (d.GetAndRemove("b") case .Ok(let kv)) { if (kv.value != 2 || d.Count != 1) return 4; } else return 5; if (!d.TryGet("a", let k, let w) || w != 1 || k != "a") return 6; return 0; } }
}

namespace P21
{
	class Program {
		public static int RunAll() { float f = Math.Cos(Math.PI_f); if (f != -1) return 1; if (Math.Truncate(2.7) != 2 || Math.Lerp(1.0f, 3.0f, 0.5f) != 2 || Math.Align(13, 8) != 16) return 2; if (Math.Abs(Math.DegreesToRadians(180.0) - Math.PI_d) > 0.001) return 3; int q = Math.DivRem(17, 5, let r); if (q != 3 || r != 2) return 4; if (Math.Distance(3, 4) != 5 || Math.Log10(1000.0) < 2.99) return 5; return 0; } }
}

namespace P22
{
	class Program {
		public static int RunAll() { uint8 a = 3, b = 9; uint8 m = Math.Max(a, b); int16 s = Math.Min((int16)4, (int16)2); uint32 u = Math.Max((uint32)4, 3); uint64 w = Math.Min(5, (uint64)3); int c = Math.Clamp(5, 0, 3); float f = Math.Max(1, 2.5f); int16 ab = Math.Abs((int16)-3); return m + s + (int)u + (int)w + c + (int)f + ab - 9 - 2 - 4 - 3 - 3 - 2 - 3; } }
}

namespace P23
{
	class T { public int S(char8 a) => 1; public int S(char8 a, int c) => 2; public int S(StringView v) => 5; public int S(params char8[] v) => 10 + v.Count; }
	class Program {
		public static int RunAll() { let t = scope T(); return t.S(params scope char8[](',', ';')) - 12; } }
}

namespace P24
{
	class T { public int S(char8 a) => 1; public int S(params char8[] v) => 10 + v.Count; }
	class Program {
		public static int RunAll() { let t = scope T(); char8[] z = scope .('a', 'b'); return t.S(params z) + t.S(z) - 24; } }
}

namespace P25
{
	class T { public int S(StringView a) => 1; public int S(params char8[] v) => 10 + v.Count; }
	class Program {
		public static int RunAll() { let t = scope T(); char8[] z = scope .('a', 'b'); return t.S(params z) + t.S(z) - 24; } }
}

namespace P26
{
	enum E { A, B }
	struct S { public int a; }
	class K { public int mN = 4; }
	class Program { static void D(int a, out E r) { r = .B; } static void D(int a, out S r) { r = .() { a = 3 }; } static void D(StringView a, out K r) { r = new .(); } static void D(StringView v, out int* r) { r = null; } static void Q(out E e) { e = .B; }
		public static int RunAll() { Q(let e); if (e != .B) return 1; E e2; D(2, out e2); if (e2 == .A) return 2; return 0; } }
}

namespace P27
{
	class K { public int mN = 4; }
	class Program { static bool D(int a, out K r) { r = new .(); return true; } static bool D(StringView v, out int[] r) { r = new .[](1, 2); return true; }
		public static int RunAll() { if (D(2, let k)) { if (k.mN != 4) return 1; delete k; } if (D("s", let arr)) { if (arr[1] != 2 || arr.Count != 2) return 2; delete arr; } return 0; } }
}

namespace P28
{
	class Program { static void D(out int[] r) { r = new .[](1, 2); } static int[] sA; static void E(out int[] r) { r = new int[](1, 2); }
		public static int RunAll() { D(let a); E(let b); int n = a[1] + b[0]; delete a; delete b; sA = new .[](4, 5); n += sA[1]; delete sA; int[] c; c = new .[](7); n += c[0]; delete c; return n - 15; } }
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
		return 0;
	}
}
