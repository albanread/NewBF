// expect: 0
// N37: struct copies through parameters, returns, arrays and events;
// overrides, labels, defaults.
using System;
using System.Collections;
struct Big { public int a, b, c, d; public this(int x) { a = x; b = x; c = x; d = x; } public int Sum() => a + b + c + d; public void Set(int v) mut { a = v; } }

class Cnt { public int n; public int Add(int x) { n += x; return n; } public static int Dbl(int x) => x * 2; }
class Base { public virtual int V() => 1; public int N() => V() * 10; public virtual Big B(Big b) { Big c = b; c.Set(9); return c; } }
class Der : Base { public override int V() => base.V() + 1; public override Big B(Big b) { Big c = base.B(b); c.b = 8; return c; } }
class Ev { public Event<delegate void(int)> e ~ _.Dispose(); public void Fire(int x) { e(x); } }
class Program {
	delegate int Op(int x); function int Fn(int x);
	static int sT = 0;
	static int32 sBad = 0;
	static void T(StringView n, bool ok) { if (ok) return; sBad++; Console.WriteLine("BAD {}", n); }
	static void M(Big b) { var c = b; c.a = 100; T("param", b.a == 1); }
	static void R(ref Big b) { b.a = 100; }
	static void O(out int a, out Big b) { a = 3; b = .(4); }
	static Big Ret(Big b) { return b; }
	static int Par(params int[] xs) { int t = 0; for (var x in xs) t = t * 10 + x; return t; }
	static int Def(int a, int b = 5, int c = 7) => a * 100 + b * 10 + c;
	static Op Mk(int k) { return new (x) => x + k; }
	static T Mx<T>(T a, T b) where T : operator T < T { return a < b ? b : a; }
	static void Swap<T>(ref T a, ref T b) { T t = a; a = b; b = t; }
	static int32 Main() {
		Big b = .(1); M(b); R(ref b); T("ref", b.a == 100); O(var i, var bb); T("out", i == 3 && bb.Sum() == 16);
		var r = Ret(b); r.a = 7; T("ret copy", b.a == 100); Ret(b).Sum();
		T("params", Par(1, 2, 3) == 123 && Par() == 0); T("def", Def(1) == 157 && Def(1, 2) == 127); T("named", Def(1, c: 2) == 152);
		Cnt c = scope .(); Op o = scope => c.Add; o(2); o(3); T("bound", c.n == 5); Fn f = => Cnt.Dbl; T("fn", f(4) == 8);
		Op k1 = Mk(10), k2 = Mk(20); T("mk", k1(1) == 11 && k2(1) == 21); delete k1; delete k2;
		Base d = scope Der(); T("virt", d.V() == 2 && d.N() == 20); Big br = d.B(b); T("virt struct", br.a == 9 && br.b == 8 && b.a == 100);
		T("is", d is Der && (d as Der) != null); Base bs = scope .(); T("as", (bs as Der) == null);
		T("mx", Mx(3, 5) == 5 && Mx(2.5, 1.5) == 2.5);
		int p = 1, q = 2; Swap(ref p, ref q); T("swap", p == 2 && q == 1);
		Big b1 = .(1), b2 = .(2); Swap(ref b1, ref b2); T("swap2", b1.a == 2 && b2.d == 1);
		Ev ev = scope .(); int tot = 0; ev.e.Add(new [&] (x) => { tot += x; }); ev.e.Add(new [&] (x) => { tot += x * 10; }); ev.Fire(2); T("event", tot == 22);
		Big[] arr = scope Big[2]; arr[0] = .(1); arr[1] = arr[0]; arr[1].a = 5; T("arr", arr[0].a == 1 && arr[1].a == 5);
		Big[2] sa = .(.(1), .(2)); var sb = sa; sb[0].a = 50; T("sized copy", sa[0].a == 1);
		Dictionary<int, Big> dd = scope .(); dd[1] = Big(1); var g = dd[1]; g.a = 5; T("dcopy", dd[1].a == 1);
		int sw = 0; for (int x < 10) { if (x == 3) continue; if (x == 6) break; sw += x; } T("loop", sw == 0 + 1 + 2 + 4 + 5);
		int w = 0; while (true) { if (++w > 4) break; } T("while", w == 5);
		do { w--; } while (w > 0); T("do", w == 0);
		outer: for (int x < 3) { for (int y < 3) { if (y == 1) continue outer; if (x == 2) break outer; w += 1; } } T("labels", w == 2);
		for (int x in 1...3) w += x; T("range", w == 8); for (int x = 5; x > 0; x -= 2) w++; T("for", w == 11);
		String s = scope .("abc"); s.Append('d'); s.Append('d'); T("app", s == "abcdd");
		T("idx", s.IndexOf("cd") == 2 && s[1] == 'b');
		s.Replace("d", "zz"); T("rep", s == "abczzzz");
		s.ToUpper(); T("up", s == "ABCZZZZ");
		StringView sv = s; T("sv", sv.Length == 7 && sv.StartsWith("ABC") && sv.Substring(3).Length == 4);
		int parts = 0; for (var pt in StringView("a,b,,c").Split(',')) parts = parts * 10 + pt.Length; T("split", parts == 1101);
		int? nn = null; nn = 5; nn += 2; T("nullable +=", nn == 7);
		return sBad;
	}
}
