// expect: 0
// ordinary programs: trees, hashes, merge sort, rules held in a dictionary, money, edit distance, channels
using System.Collections;
using System;

namespace P1
{
	class Program { class Node<T> { public T v; public Node<T> l, r; public this(T x) { v = x; } public ~this() { delete l; delete r; } } class Tree<T> where T : IOpComparable { Node<T> root ~ delete _; public int Count; public bool Insert(T x) { Node<T>* at = &root; while (*at != null) { let c = x <=> (*at).v; if (c == 0) return false; at = c < 0 ? &(*at).l : &(*at).r; } *at = new Node<T>(x); Count++; return true; } public void Walk(delegate void(T) f) => Walk(root, f); void Walk(Node<T> n, delegate void(T) f) { if (n == null) return; Walk(n.l, f); f(n.v); Walk(n.r, f); } public int Depth(Node<T> n) => n == null ? 0 : 1 + Math.Max(Depth(n.l), Depth(n.r)); public int Depth() => Depth(root); } public static int RunAll() { let t = scope Tree<int>(); for (let x in int[7](5, 2, 8, 1, 9, 2, 7)) t.Insert(x); int s = 0, last = -1; t.Walk(scope [&] (x) => { if (x <= last) s += 100; last = x; s += x; }); return s - 32 + t.Count - 6 + t.Depth() - 3; } }
}

namespace P2
{
	class Program { static uint32 Hash(StringView s) { uint32 h = 2166136261; for (let c in s.RawChars) { h ^= (uint32)c; h = h &* 16777619; } return h; } static void Hex(uint32 v, String o) { const String D = "0123456789abcdef"; for (int i = 28; i >= 0; i -= 4) o.Append(D[(int)(v >> i) & 15]); } public static int RunAll() { let o = scope String(); Hex(Hash("hello"), o); let p = scope String(); p.AppendF("{:x8}", Hash("hello")); return o == "4f9f2cab" && p == o ? 0 : 1; } }
}

namespace P3
{
	class Program { static int sLive; struct Guard { int* p; public this(int* q) { p = q; (*p)++; } public void Dispose() { (*p)--; } } static int Deep(int n) { let g = Guard(&sLive); defer g.Dispose(); if (n == 0) return sLive; return Deep(n - 1); } public static int RunAll() { return Deep(4) - 5 + sLive; } }
}

namespace P4
{
	class Program { static void Merge(int[] a, int[] b, int lo, int hi) { if (hi - lo < 2) return; let mid = (lo + hi) / 2; Merge(a, b, lo, mid); Merge(a, b, mid, hi); int i = lo, j = mid; for (int k = lo; k < hi; k++) { if (i < mid && (j >= hi || a[i] <= a[j])) b[k] = a[i++]; else b[k] = a[j++]; } Array.Copy(b, lo, a, lo, hi - lo); } public static int RunAll() { int[] a = scope .(5, 3, 9, -1, 0, 3, 8); Merge(a, scope int[a.Count], 0, a.Count); for (int i = 1; i < a.Count; i++) if (a[i - 1] > a[i]) return 1; return a[0] + 1 + a[a.Count - 1] - 9; } }
}

namespace P5
{
	class Program { public delegate bool Rule(StringView s, out int used); static Dictionary<StringView, Rule> sR = new .() ~ DeleteDictionaryAndValues!(_); static bool Digits(StringView s, out int used) { used = 0; while (used < s.Length && s[used].IsDigit) used++; return used > 0; } static bool Word(StringView s, out int used) { used = 0; for (let c in s.RawChars) { if (!c.IsLetter) break; used++; } return used > 0; } public static int RunAll() { sR["n"] = new => Digits; sR["w"] = new => Word; let o = scope String(); StringView s = "ab12cd3"; while (!s.IsEmpty) { bool any = false; for (let (k, r) in sR) if (r(s, let n)) { o.Append(k); s.RemoveFromStart(n); any = true; break; } if (!any) return 5; } return o == "wnwn" ? 0 : 1; } }
}

namespace P6
{
	class Program { struct Money : IHashable, IParseable<Money> { public int64 cents; public this(int64 c) { cents = c; } public static Money operator+(Money a, Money b) => .(a.cents + b.cents); public static Money operator-(Money a) => .(-a.cents); public static Money operator*(Money a, int n) => .(a.cents * n); public static int operator<=>(Money a, Money b) => a.cents <=> b.cents; public static bool operator==(Money a, Money b) => a.cents == b.cents; public int GetHashCode() => (int)cents; public static Result<Money> Parse(StringView s) { let dot = s.IndexOf('.'); if (dot < 0) return .Err; let a = Try!(int64.Parse(s.Substring(0, dot))); let b = Try!(int64.Parse(s.Substring(dot + 1))); return Money(a * 100 + b); } public override void ToString(String s) { s.AppendF("${}.{:D2}", cents / 100, cents % 100); } } public static int RunAll() { let m = Money.Parse("12.34").Value; var t = m * 2 + -Money(68); t += Money(5); let s = t.ToString(.. scope .()); bool bad = Money.Parse("x") case .Err; return s == "$24.05" && bad && m < t && !(m == t) ? 0 : 1; } }
}

namespace P7
{
	class Program { static int Dist(StringView a, StringView b) { let d = new int[a.Length + 1, b.Length + 1]; defer delete d; for (int i <= a.Length) d[i, 0] = i; for (int j <= b.Length) d[0, j] = j; for (int i = 1; i <= a.Length; i++) for (int j = 1; j <= b.Length; j++) { let c = a[i - 1] == b[j - 1] ? 0 : 1; d[i, j] = Math.Min(Math.Min(d[i - 1, j] + 1, d[i, j - 1] + 1), d[i - 1, j - 1] + c); } return d[a.Length, b.Length]; } public static int RunAll() { return Dist("kitten", "sitting") - 3 + Dist("", "abc") - 3; } }
}

namespace P8
{
	class Program { class Channel<T> where T : struct { T[] buf ~ delete _; int r, w, n; public this(int c) { buf = new T[c]; } public bool Send(T v) { if (n == buf.Count) return false; buf[w] = v; w = (w + 1) % buf.Count; n++; return true; } public bool Recv(out T v) { v = default; if (n == 0) return false; v = buf[r]; r = (r + 1) % buf.Count; n--; return true; } public int Count => n; } struct Msg { public int8 kind; public int64 data; public int8 tail; } public static int RunAll() { let c = scope Channel<Msg>(4); int sent = 0, got = 0; for (int i < 20) { if (c.Send(.() { kind = 1, data = i, tail = (.)i })) sent++; if (i % 2 == 0 && c.Recv(let m)) got += (int)m.data - m.tail + 1; } while (c.Recv(var m)) got += m.kind; return got - sent; } }
}

namespace P9
{
	class Program { static void Row(String o, params Object[] a) { for (let x in a) { if (@x.Index > 0) o.Append("|"); if (x == null) o.Append("-"); else x.ToString(o); } o.Append("\n"); } public static int RunAll() { let o = scope String(); Row(o, 1, "two", 3.5f, null, 'c', true); Row(o); Row(o, (int8)-4); return o == "1|two|3.5|-|c|true\n\n-4\n" || o == "1|two|3.5|-|c|True\n\n-4\n" ? 0 : 1; } }
}

namespace P10
{
	class Program { enum Suit { Clubs, Hearts, Spades } struct Card { public Suit s; public int8 r; public override void ToString(String o) { const char8*[?] R = .("2", "3", "J", "A"); o.Append(R[r]); o.Append(s.ToString(.. scope .())[0]); } } static void Deck(List<Card> d) { for (let s in Enum.GetValues<Suit>()) for (int8 r = 0; r < 4; r++) d.Add(.() { s = s, r = r }); } public static int RunAll() { let d = scope List<Card>(); Deck(d); d.Sort(scope (a, b) => { let c = b.r <=> a.r; if (c != 0) return c; return (int)a.s - (int)b.s; }); let o = scope String(); for (int i < 4) o.Append(d[i]); return d.Count - 12 + (o.StartsWith("AC") ? 0 : 1); } }
}

namespace P11
{
	class Program { static void F(Span<char8> b, int v) { var v; for (int i = b.Length - 1; i >= 0; i--) { b[i] = (char8)('0' + v % 10); v /= 10; } } public static int RunAll() { char8[6] b = ?; F(b, 1234); let s = StringView(&b, 6); char8[] c = scope char8[4]; F(c, 77); F(Span<char8>(&b, 2), 99); return s == "991234" && StringView(c, 0, 4) == "0077" ? 0 : 1; } }
}

namespace P12
{
	class Base { protected int mN; public int N => mN; public virtual Base With(int n) { mN = n; return this; } public virtual void Say(String o) => o.AppendF("B{}", mN); } class Derived : Base { protected String mT = new .("d") ~ delete _; public new Derived With(int n) { base.With(n + 1); return this; } public override void Say(String o) { base.Say(o); o.Append(mT); } } class Program { public static int RunAll() { let d = scope Derived()..With(2); let o = scope String(); Base b = d; b.Say(o); b.With(7).Say(o); return o == "B3dB7d" && d.N == 7 ? 0 : 1; } }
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
		return 0;
	}
}
