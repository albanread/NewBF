// expect: 0
// N37: conversions and indexers of a struct in a namespace, mut methods through
// ref, a tree that deletes itself, events, flags, labelled loops, slices.
using System;
using System.Collections;
using Geo;
namespace Geo { struct Pt { public int32 x, y; public int32 this[int i] { get { return i == 0 ? x : y; } set mut { if (i == 0) x = value; else y = value; } } public void Move(int32 d) mut { x += d; y -= d; } public static implicit operator Pt(int32 v) { Pt p; p.x = v; p.y = v; return p; } public static explicit operator int32(Pt p) => p.x + p.y; public override void ToString(String s) { s.AppendF("<{},{}>", x, y); } public int GetHashCode() => x * 31 + y; public static bool operator==(Pt a, Pt b) => a.x == b.x && a.y == b.y; } }
abstract class Node { public abstract int Eval(); public static Node Mk(int k) { if (k == 0) return new Lit(5); return new Sum(Mk(k - 1), new Lit(k)); } }
class Lit : Node { int v; public this(int a) { v = a; } public override int Eval() => v; }
class Sum : Node { Node a ~ delete _; Node b ~ delete _; public this(Node x, Node y) { a = x; b = y; } public override int Eval() => a.Eval() + b.Eval(); }
class Cnt { public static int sLive; public int id; public this() { id = ++sLive; } public ~this() { sLive--; } }
struct Pair<A, B> { public A a; public B b; public this(A x, B y) { a = x; b = y; } public Pair<B, A> Swap() => .(b, a); }
[AllowDuplicates] enum Bits : uint8 { None = 0, A = 1, B = 2, C = 4, AB = A | B }
class Ev { public Event<delegate void(int)> mE ~ _.Dispose(); public void Fire(int v) { mE(v); } }
class Program {
	static int32 sBad = 0;
	static void T(StringView n, bool ok) { if (ok) return; sBad++; Console.WriteLine("BAD {}", n); }
	static void Add(ref Geo.Pt p) { p.Move(2); p.x *= 10; }
	static void Out(out int a, out String b) { a = 3; b = "q"; }
	static int Opt(int a, int b = 2, int c = 3) => a * 100 + b * 10 + c;
	static T Max<T>(T a, T b) where T : IOpComparable => a > b ? a : b;
	static int Loop() { int s = 0; outer: for (int i < 5) { for (int j < 5) { if (j == 3) continue outer; if (i == 3) break outer; s += i * j; } } return s; }
	static int Sw(int v) { switch (v) { case 1, 2: return 12; case 3: fallthrough; case 4: return 34; default: return 0; } }
	static int32 Main() {
		Geo.Pt p = 4; Add(ref p); T("mut", p.x == 60 && p.y == 2);
		p[1] = 7; p[0] += 1; T("ix", p[0] == 61 && p.y == 7 && (int32)p == 68);
		String s = scope .(); s.AppendF("{}", p); T(s, s == "<61,7>"); var arr = scope Pt[3]; arr[1] = p; arr[1].Move(1); arr[2] = arr[1]; arr[2].x = 0; T("arr", p.x == 61 && arr[1].x == 62 && arr[2].y == 6 && arr[0] == 0);
		Node n = Node.Mk(4); T("node", n.Eval() == 15);
		delete n; { let a = scope Cnt(); let b = new Cnt(); delete b; T("live", Cnt.sLive == 1 && a.id == 1); } T("live0", Cnt.sLive == 0);
		for (int i < 3) { let c = scope Cnt(); T("lp", c.id == 1); }
		let pr = Pair<int, String>(1, "z"); let sw = pr.Swap(); T("pair", sw.a == "z" && sw.b == 1);
		Bits b1 = .A | .C; b1 &= ~.A; T("bits", b1 == .C && (Bits.AB & .B) != 0 && b1.HasFlag(.C) && !b1.HasFlag(.A));
		b1 |= .B; T("b2", (uint8)b1 == 6);
		int hits = 0; let ev = scope Ev(); ev.mE.Add(new [&] (v) => { hits += v; }); ev.mE.Add(new [&] (v) => { hits *= v; }); ev.Fire(3); T("ev", hits == 9);
		Out(let oa, let ob); T("out", oa == 3 && ob == "q");
		T("opt", Opt(1) == 123 && Opt(1, 5) == 153 && Opt(1, c: 9) == 129);
		T("max", Max(3, 9) == 9 && Max(2.5f, 1.5f) == 2.5f);
		T("loop", Loop() == 9);
		T("sw", Sw(2) == 12 && Sw(3) == 34 && Sw(9) == 0);
		List<String> ls = scope .(); for (int i < 3) ls.Add(scope:: $"n{i}"); String j = scope .(); for (let q in ls) { if (!j.IsEmpty) j.Append(","); j.Append(q); } T(j, j == "n0,n1,n2"); T("cont", ls.Contains("n1") && !ls.Contains("n9"));
		int w = 0; while (true) { if (++w > 4) break; if (w == 2) continue; } T("w", w == 5);
		do { w--; } while (w > 2); T("do", w == 2);
		StringView sv = "hello world"; T("sv", sv.Substring(6) == "world" && sv.IndexOf('o') == 4 && sv.StartsWith("he"));
		char8 ch = 'a'; ch++; T("ch", ch == 'b' && (int)ch == 98 && ch.ToUpper == 'B' && ('a' + 2) == 'c' && 'd' - 'a' == 3);
		float ff = 7; ff /= 2; ff -= 0.5f; T("ff", ff == 3 && (int)-3.7f == -3 && -7 / 2 == -3 && -7 % 3 == -1);
		int sc = 1 << 40; T("sc", sc == 1099511627776 && (sc >> 38) == 4);
		int[4] fx = .(1, 2, 3, ); int[4] fy = fx; fy[0] = 9; T("fx", fx[0] == 1 && fx[3] == 0 && fy[0] == 9 && fx.Count == 4);
		int tot = 0; for (let v in fx) tot += v; for (var v in ref fy) v *= 2; T("fxs", tot == 6 && fy[0] == 18 && fy[2] == 6);
		return sBad;
	}
}
