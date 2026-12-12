// expect: 0
// N37: generic classes over payload enums, delegates, static properties,
// destructor order, `var a = scope int[4]`.
using System;
using System.Collections;
enum Op { case Add(int a, int b); case Neg(int a); case Nop; public int Ev() { switch (this) { case .Add(let a, let b): return a + b; case .Neg(let a): return -a; default: return 0; } } public static Op Mk(int x) => .Neg(x); }
class Node<T> { public T v; public Node<T> nx; public this(T x) { v = x; } public ~this() { delete nx; Program.sD++; } }
class Stack<T> { Node<T> h ~ delete _; public int n; public void Push(T v) { let x = new Node<T>(v); x.nx = h; h = x; n++; } public T Pop() { let x = h; h = x.nx; x.nx = null; let v = x.v; delete x; n--; return v; } }
delegate T Fold<T>(T a, T b);
class Animal { public virtual void Say(String o) { o.Append("?"); } public String mN ~ delete _; public this(StringView s) { mN = new String(); mN.Append(s); } }
class Dog : Animal { public this() : base("dog") { } public override void Say(String o) { base.Say(o); o.Append("woof"); } }
class Cnt { static int sN = 5; public static int N { get { return sN; } set { sN = value; } } public int mA = sN, mB = 2; public this() { mB += mA; } public this(int x) : this() { mA = x; } }
struct Acc { int t; public void Add(int x) mut { t += x; } public int T => t; }
class Program {
	public static int sD;
	static int32 sBad = 0;
	static void T(StringView n, bool ok) { if (ok) return; sBad++; Console.WriteLine("BAD {}", n); }
	static TR Map<TA, TR>(TA a, delegate TR(TA) f) => f(a);
	static int Ap(function int(int) f, int x) => f(x);
	static int Rec(int n) => n <= 1 ? 1 : n * Rec(n - 1);
	static void Out(out int a, ref int b) { a = b; b = 9; }
	static (int, int) Two() => (3, 4);
	static Result<int> Half(int x) { if (x % 2 != 0) return .Err; return x / 2; }
	static int UseTry(int x) { let h = Half(x); if (h case .Err) return -1; return h.Value; }
	static int32 Main() {
		List<Op> ops = scope .() { .Add(1, 2), .Neg(5), .Nop }; int t = 0; for (let o in ops) t = t * 10 + o.Ev(); T("ops", t == (3 * 10 - 5) * 10);
		Op o1 = Op.Mk(4); T("mk", o1.Ev() == -4);
		ops[0] = .Neg(1); T("opset", ops[0].Ev() == -1);
		Dictionary<int, Op> dop = scope .(); dop[1] = .Add(2, 2); T("dop", dop[1].Ev() == 4);
		{ let st = scope Stack<Op>(); st.Push(.Add(1, 1)); st.Push(.Neg(3)); T("pop", st.Pop().Ev() == -3 && st.n == 1); st.Push(.Nop); } T("dtors", sD == 3);
		T("map", Map<int, String>(3, scope (x) => "s") == "s"); T("map2", Map<String, int>("abc", scope (s) => s.Length) == 3); T("ap", Ap( => Rec, 5) == 120);
		Fold<int> fo = scope (a, b) => a * b; T("fold", fo(6, 7) == 42);
		int acc = 1; delegate void(int) ad = scope [&] (x) => { acc *= x; if (x > 1) acc++; }; for (int i in 1...3) ad(i); T("ad", acc == 10);
		let d = scope Dog(); String s = scope .(); d.Say(s); Animal an = d; an.Say(s); T("base", s == "?woof?woof" && an.mN == "dog");
		Cnt.N = 7; let c = scope Cnt(1); T("init", c.mA == 1 && c.mB == 9); Cnt.N += 2; Cnt.N++; T("sprop", Cnt.N == 10);
		Acc ac = .(); ac.Add(3); var ac2 = ac; ac2.Add(4); T("acc", ac.T == 3 && ac2.T == 7);
		Acc[3] aa = .(); aa[1].Add(5); T("aa", aa[1].T == 5 && aa[0].T == 0);
		for (var q in ref aa) q.Add(1); T("aa2", aa[0].T == 1 && aa[1].T == 6);
		int b = 2; Out(var a, ref b); T("out", a == 2 && b == 9);
		let (p, q2) = Two(); T("two", p * 10 + q2 == 34);
		T("half", UseTry(8) == 4 && UseTry(3) == -1);
		T("rget", (Half(6) case .Ok(let hv)) && hv == 3);
		let sb = scope String(); for (int i = 0; i < 3; i++) { int j = i * 2; defer { sb.Append(j); } if (i == 1) continue; sb.Append('x'); } T("defer loop", sb == "x02x4");
		sb.Clear(); for (let ch in StringView("a,b").Split(',')) { sb.Append(ch); sb.Append(';'); } T("spl", sb == "a;b;");
		sb.Clear();
		char8 cc = 'x'; switch (cc) { case 'a': T("c", false);
		case 'x': b = 1; } T("csw", b == 1);
		int64 big = 1L << 40; T("big", big == 1099511627776 && (int32)(big >> 38) == 4);
		uint32 h = 2166136261; String hs = scope .("ab"); for (int hi < 2) h = (h ^ (uint32)hs[hi]) * 16777619; T("fnv", h == 0x4d2505ca);
		uint64 m = 0xFFFFFFFFFFFFFFFF; T("u64", m / 2 == 0x7FFFFFFFFFFFFFFF && m > 1 && (m >> 63) == 1);
		T("cmp", (uint32)3000000000 > 5 && (int32)-1 < 0);
		var arr = scope int[4]; arr[3] = 3; arr[0] = 5; T("arr", arr[3] == 3);
		return sBad;
	}
}
