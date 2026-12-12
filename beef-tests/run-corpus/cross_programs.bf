// expect: 0
// N37: a stack machine over payload enums, shapes, complex numbers as keys,
// events, lists in a dictionary, a checksum.
using System;
using System.Collections;
namespace N1 { class Same { public int V => 1; } static class Ut { public static int Dbl(this int x) => x * 2; public static T Last<T>(this List<T> l) => l[l.Count - 1]; } }
namespace N2 { using N1; class Use { public int G() => scope Same().V + 4.Dbl(); } }
abstract class Shape { public abstract double Area { get; } public abstract void Scale(double k); public virtual String Name => "shape"; public double Twice() => Area * 2; }
class Sq : Shape { double mS; public this(double s) { mS = s; } public override double Area => mS * mS; public override void Scale(double k) { mS *= k; } public override String Name { get { return "sq"; } } }
class Ci : Shape { public double r = 1; public override double Area => r * r * 3; public override void Scale(double k) { r *= k; } }
class Node<T> { public T val; public Node<T> next; public this(T v) { val = v; } }
class Stk<T> { Node<T> mTop; public int Count { get; private set; } public ~this() { while (mTop != null) { let n = mTop; mTop = n.next; delete n; } } public void Push(T v) { let n = new Node<T>(v); n.next = mTop; mTop = n; Count++; } public Result<T> Pop() { if (mTop == null) return .Err; let n = mTop; mTop = n.next; T v = n.val; delete n; Count--; return v; } public bool Peek(out T v) { v = default; if (mTop == null) return false; v = mTop.val; return true; } }
enum Cmd { case Push(int v); case Add; case Mul; case Neg; case Jmp(int to, bool ifz); }
struct Cplx : IHashable { public double re, im; public this(double r, double i = 0) { re = r; im = i; } public static Cplx operator+(Cplx a, Cplx b) => .(a.re + b.re, a.im + b.im); public static Cplx operator*(Cplx a, Cplx b) => .(a.re * b.re - a.im * b.im, a.re * b.im + a.im * b.re); public static bool operator==(Cplx a, Cplx b) => a.re == b.re && a.im == b.im; public int GetHashCode() => (int)(re * 31 + im); public override void ToString(String s) { s.AppendF("{}+{}i", re, im); } }
class Acc { public int bal; public delegate void ChD(int o, int n); public Event<ChD> OnCh ~ _.Dispose(); public int Bal { get => bal; set { let o = bal; bal = value; OnCh(o, value); } } }
class Program {
	static int32 sBad = 0;
	static void T(StringView n, bool ok) { if (ok) return; sBad++; Console.WriteLine("BAD {}", n); }
	static int Run(Span<Cmd> cs) { let st = scope Stk<int>(); int pc = 0; int fuel = 100; while (pc < cs.Length && fuel-- > 0) { switch (cs[pc++]) { case .Push(let v): st.Push(v); case .Add: int a = st.Pop(); int b = st.Pop(); st.Push(a + b); case .Mul: int a = st.Pop(); int b = st.Pop(); st.Push(a * b); case .Neg: st.Push(-st.Pop().Value); case .Jmp(let to, let z): if (!z) { pc = to; } else { st.Peek(let t); if (t == 0) pc = to; } } } return st.Pop(); }
	static int Fib(int n) { return n < 2 ? n : Fib(n - 1) + Fib(n - 2); }
	static (int q, int r) Dm(int a, int b) => (a / b, a % b);
	static void Sort(Span<int> a) { for (int i = 1; i < a.Length; i++) { int x = a[i]; int j = i - 1; while (j >= 0 && a[j] > x) { a[j + 1] = a[j]; j--; } a[j + 1] = x; } }
	static int32 Main() {
		T("ns", scope N2.Use().G() == 9);
		let l = scope List<Shape>() { scope Sq(2), scope Ci() }; double t = 0; for (let s in l) { s.Scale(2); t += s.Area; } T("shapes", t == 16 + 12 && l[0].Name == "sq" && l[1].Name == "shape" && l[0].Twice() == 32);
		T("run", Run(Cmd[?](.Push(3), .Push(4), .Add, .Neg, .Push(2), .Mul)) == -14); T("run2", Run(Cmd[?](.Push(0), .Jmp(3, true), .Push(9), .Push(5), .Add)) == 5);
		T("fib", Fib(15) == 610); let dm = Dm(17, 5); T("dm", dm.q == 3 && dm.r == 2); let (q, r) = Dm(-17, 5); T("dm2", q == -3 && r == -2);
		Cplx c = .(1, 2); c += .(1); c *= c; T("cplx", c == .(0, 8));
		let d = scope Dictionary<Cplx, int>(); d[c] = 3; d[Cplx(0, 8)] += 4; T("dk", d.Count == 1 && d[c] == 7);
		String cs = scope $"{c}"; T("cs", cs == "0+8i");
		int[6] ar = .(5, 2, 8, 1, 9, 3); Sort(ar); T("sort", ar[0] == 1 && ar[5] == 9 && ar[2] == 3);
		int log = 0; { let a = scope Acc(); a.OnCh.Add(new [&] (o, n) => { log += n - o; }); a.Bal = 5; a.Bal += 10; T("ev", log == 15 && a.Bal == 15);
		a.Bal++; T("ev2", log == 16); }
		let st = scope Stk<Cplx>(); st.Push(.(1)); st.Push(c); if (st.Pop() case .Ok(let x)) T("pop", x == c);
		T("cnt", st.Count == 1);
		T("perr", (st.Pop() case .Ok) && (st.Pop() case .Err));
		let sl = scope List<String>(); for (int i < 3) sl.Add(scope:: $"i{i}"); String jn = scope .(); for (let s in sl) { if (jn.Length > 0) jn.Append(","); jn.Append(s); } T("join", jn == "i0,i1,i2");
		var dd = scope Dictionary<String, List<int>>(); defer { for (let v in dd.Values) delete v; } void Put(String k, int v) { if (!dd.ContainsKey(k)) dd[k] = new List<int>(); dd[k].Add(v); } Put("a", 1); Put("b", 2); Put("a", 3); T("dl", dd["a"].Count == 2 && dd["a"][1] == 3 && dd["b"][0] == 2);
		int tot = 0; for (let (k, v) in dd) tot += v.Count * (k == "a" ? 10 : 1); T("dl2", tot == 21);
		dd.Remove("zz"); T("dl3", dd.Count == 2);
		if (dd.TryGetValue("b", let bl)) { bl.Add(7); } T("dl4", dd["b"].Count == 2);
		char8 ch = 'a'; ch += 2; T("ch", ch == 'c' && ch.IsLetter && ch.ToUpper == 'C' && (int)ch == 99);
		int h = 0; String abc = "abc"; for (int k < 3) h = h * 31 + (int)abc[k]; T("h", h == 96354);
		uint32 crc = 0xFFFFFFFF; uint8[3] by = .(1, 2, 3); for (uint8 b in by) { crc ^= b; for (int i < 8) crc = (crc >> 1) ^ ((crc & 1) != 0 ? 0xEDB88320 : 0); } crc = ~crc; T("crc", crc == 0x55BC801D);
		return sBad;
	}
}
