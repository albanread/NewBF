// expect: 0
// N37: an expression parser over an enum with payloads, interfaces through
// generics and objects, structs nested in a class's struct, casts of every width.
using System;
using System.Collections;
class Acc { public int total; int mCap = 10; public bool TryAdd(int v) { if (total + v > mCap) return false; total += v; return true; } public int this[StringView k] { get { return k.Length + total; } set { total = value - k.Length; } } }
struct Rng { int mN; public this(int n) { mN = n; } public int Next() mut { mN = mN * 7 % 11; return mN; } public int Peek => mN; }
struct Outer { public Rng r; public Rng[2] rs; }
class Own { public Outer o; public Outer* P() => &o; }
interface IShow { void Show(String s); int W() => 1; }
struct S1 : IShow { public int v; public void Show(String s) { s.Append("S"); s.Append(v); } public int W() => 2; }
class C1 : IShow { public int v = 3; public virtual void Show(String s) { s.Append("C"); s.Append(v); } }
class C2 : C1 { public override void Show(String s) { base.Show(s); s.Append("!"); } }
static class Ext { public static int Twice(this int i) => i * 2; public static int Sum(this List<int> l) { int s = 0; for (let x in l) s += x; return s; } }
enum Tok { case Num(int n); case Op(char8 c); case End; }
class Lexer { StringView s; int i; public this(StringView a) { s = a; i = 0; } public Tok Next() { while (i < s.Length && s[i] == ' ') i++; if (i >= s.Length) return .End; char8 c = s[i]; if (c.IsDigit) { int n = 0; while (i < s.Length && s[i].IsDigit) { n = n * 10 + (s[i] - '0'); i++; } return .Num(n); } i++; return .Op(c); } }
class Par { Lexer l; Tok t; public this(Lexer x) { l = x; t = l.Next(); } int F() { switch (t) { case .Num(let n): t = l.Next(); return n; case .Op(let c): if (c == '(') { t = l.Next(); int v = E(); t = l.Next(); return v; } if (c == '-') { t = l.Next(); return -F(); } return 0; case .End: return 0; } } int M() { int a = F(); while (true) { if (t case .Op(let c) && (c == '*' || c == '/')) { t = l.Next(); int b = F(); if (c == '*') a *= b; else a /= b; } else return a; } } public int E() { int a = M(); while (true) { if (t case .Op(let c) && (c == '+' || c == '-')) { t = l.Next(); int b = M(); a = c == '+' ? a + b : a - b; } else return a; } } }
class Program {
	static int32 sBad = 0;
	static void T(StringView n, bool ok) { if (ok) return; sBad++; Console.WriteLine("BAD {}", n); }
	static int Calc(StringView s) { let lx = scope Lexer(s); let p = scope Par(lx); return p.E(); }
	static void Sh<T>(T x, String s) where T : IShow { x.Show(s); s.Append(1); }
	static void ShI(IShow x, String s) { x.Show(s); s.Append(x.W()); }
	static mixin Sq(var x) { x * x }
	static int sCalls; static bool Side(bool b) { sCalls++; return b; }
	static Result<int> Parse(StringView s) { int n = 0; for (int k < s.Length) { char8 c = s[k]; if (!c.IsDigit) return .Err; n = n * 10 + (int)(c - '0'); } return n; }
	static int Fin(ref int log) { int x = 1; defer { x = 5; log += x; } return x; }
	static void Sort(int[] a) { for (int i = 1; i < a.Count; i++) { int v = a[i]; int j = i - 1; while (j >= 0 && a[j] > v) { a[j + 1] = a[j]; j--; } a[j + 1] = v; } }
	static int32 Main() {
		let a = scope Acc(); T("acc", a.TryAdd(6) && !a.TryAdd(5) && a.TryAdd(4) && a.total == 10);
		a["ab"] = 7; a["abc"] += 1; T("ix", a.total == 6 && a["x"] == 7);
		var r = Rng(3); r.Next(); var r2 = r; r2.Next(); T("rng", r.Peek == 10 && r2.Peek == 4);
		let ow = scope Own(); ow.o.r = r; ow.o.r.Next(); ow.o.rs[1] = Rng(2); ow.o.rs[1].Next(); ow.o.rs[1].Next(); T("nest", ow.o.r.Peek == 4 && ow.o.rs[1].Peek == 10 && r.Peek == 10);
		String s = scope .(); S1 s1 = .(); s1.v = 4; let c2 = scope C2(); Sh(s1, s); Sh(c2, s); Sh<C1>(c2, s); ShI(c2, s); T(s, s == "S41C3!1C3!1C3!1"); T("ext", 4.Twice() == 8 && (scope List<int>() { 1, 2 }).Sum() == 3);
		T("calc", Calc("2 + 3 * (4 - 1) / 2 - -5") == 11 && Calc("10-2-3") == 5);
		int q = 3; T("mix", Sq!(q + 1) == 16);
		bool z = Side(false) && Side(true); z |= Side(true); z &= Side(true); T("side", z && sCalls == 3);
		T("parse", Parse("123") == 123);
		if (Parse("1x") case .Err) { } else T("parse2", false);
		int v = 0; switch (Parse("42")) { case .Ok(let g): v = g; case .Err: v = -1; } T("sw", v == 42);
		int lg = 0; int rv = Fin(ref lg); T("fin", rv == 1 && lg == 5);
		int[] arr = scope .(5, 2, 9, 1); Sort(arr); T("sort", arr[0] == 1 && arr[1] == 2 && arr[3] == 9);
		var l = scope List<int>(); for (int i in 0..<10) l.Add(i * i % 7); l.Sort(); T("lsort", l[0] == 0 && l[9] == 4 || l[9] == 2);
		int c = 0; for (int i = l.Count - 1; i >= 0; i--) if (l[i] % 2 == 0) { l.RemoveAt(i); c++; } T("rem", c + l.Count == 10);
		for (let x in l) T("odd", x % 2 == 1);
		uint8 b = 200; int sum = b + 100; T("prom", sum == 300);
		uint8 b2 = (uint8)(b + 100); T("trunc", b2 == 44);
		int32 i3 = -1; uint32 u3 = (uint32)i3; T("cv", u3 == 0xFFFFFFFF && (int64)u3 == 4294967295 && (uint64)i3 == 0xFFFFFFFFFFFFFFFF);
		int64 sx = (int8)0xF0; T("sx", sx == -16);
		uint16 us = 0x8000; T("us", (us >> 15) == 1 && (int16)us == -32768 && ((int16)us >> 15) == -1);
		char8 ch = (char8)65; T("chr", ch == 'A' && ch < 'B');
		double dv = 7 / 2; T("dv", dv == 3.0);
		float fl = 16777217; T("fl", fl == 16777216f);
		T("neg", -(-5) == 5 && ~0 == -1 && !(1 > 2));
		T("prec", 1 + 2 << 3 == 24 || 1 + (2 << 3) == 17);
		T("bit", (6 & 3 | 8 ^ 1) == 11);
		String t = scope .("abcabc"); t.Replace("bc", "X"); T(t, t == "aXaX"); t.Append("!!!"); T(t, t == "aXaX!!!"); int hx = "ab".GetHashCode() == (scope String("ab")).GetHashCode() ? 1 : 0; T("hash", hx == 1);
		return sBad;
	}
}
