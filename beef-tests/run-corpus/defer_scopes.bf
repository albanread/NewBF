// expect: 0
// N37: `defer F(a)` and `defer delete p` compute the receiver, the arguments
// and the pointer at the `defer`; `defer { … }` reads its variables when it
// runs. `defer::` in an inner block waits for the end of the method, once for
// each time it ran, newest first; `defer:mixin` for the end of the mixin.
using System;
using System.Collections;
class Log { public static String s = new .() ~ delete _; public static void A(StringView x) { s.Append(x); } public static void N(int n) { s.Append(n); s.Append(' '); } public static int32 sBad = 0;
	public static void Flush(StringView n, StringView want) {
		if (s != want) { Console.WriteLine("{}: `{}`, not `{}`", n, s, want); sBad++; }
		s.Clear();
	} }
class D { public int n; public this(int x) { n = x; } public void Say() { Log.N(n); } public ~this() { Log.A("~"); Log.N(n); } }
struct SV { public int v; public void Dispose() mut { Log.A("d"); Log.N(v); v = 0; } public int Get() => v; }
class Program {
	static int Arg(int x) { Log.A("a"); return x; }
	static void Use(int a, int b) { Log.A("u"); Log.N(a * 10 + b); }
	static void F1() { int i = 1; defer Log.N(i); i = 2; defer { Log.N(i); } i = 3; }
	static void F2() { for (int i < 3) { defer:: Log.N(i); Log.N(i + 100); } Log.N(999); }
	static int F3(int stop) { int total = 0; for (int i < 5) { if (i == stop) return total; defer:: Log.N(i); defer:: { Log.N(total); } total += 10; } return -1; }
	static void F4(bool b) { if (b) { D d = new D(7); defer:: delete d; d = null; Log.A("in "); } Log.A("out "); }
	static void F5() { defer Use(Arg(1), Arg(2)); Log.A("body"); }
	static void F6() { D d = new D(1); D e = d; defer delete d; defer d.Say(); d = new D(2); defer delete d; Log.A("| "); e.n = 5; }
	static void F7() { scope D(1); if (true) { defer:: Log.N(50); scope:: D(2); scope D(3); } scope D(4); Log.A("e "); }
	static void F8() { if (true) { SV s = .() { v = 4 }; defer:: s.Dispose(); s.v = 5; } Log.A("x "); }
	static void F9() { String str = scope .("q"); for (int c < 3) { if (c == 1) { defer:: Log.A(str); break; } } str.Append("z"); Log.A("end "); }
	static void F10() { SV s = .() { v = 1 }; defer s.Dispose(); s.v = 2; delegate void(int) g = scope (x) => { Log.N(x); }; int k = 8; defer g(k); k = 9; }
	static mixin M(int n) { if (n > 0) { defer:mixin Log.N(n); Log.A("m "); } Log.A("n "); n }
	static void F11() { int r = M!(3); Log.N(r); for (int i < 2) { M!(i); } }
	static Result<int> F12() { for (int i < 3) { defer:: Log.N(i); if (i == 1) return .Ok(i * 7); } return .Err; }
	static void F13(ref int v) { for (int i < 3) { defer:: { v *= 2; v++; } } v = 1; }
	static int F14() { int x = 1; defer { x = 100; } for (int i < 2) { defer:: { x = 50; } } return x; }
	static int32 Main() {
		F1(); Log.Flush("F1", "3 1 ");
		F2(); Log.Flush("F2", "100 101 102 999 2 1 0 ");
		int t = F3(2); Log.N(t); Log.Flush("F3", "20 1 20 0 20 ");
		F3(9); Log.Flush("F3b", "50 4 50 3 50 2 50 1 50 0 ");
		F4(true); F4(false); Log.Flush("F4", "in out ~7 out ");
		F5(); Log.Flush("F5", "aabodyu12 ");
		F6(); Log.Flush("F6", "| ~2 5 ~5 ");
		F7(); Log.Flush("F7", "~3 e ~4 ~2 50 ~1 ");
		F8(); Log.Flush("F8", "x d5 ");
		F9(); Log.Flush("F9", "end qz");
		F10(); Log.Flush("F10", "8 d2 ");
		F11(); Log.Flush("F11", "m n 3 n m n 1 3 ");
		Log.N(F12().Value); Log.Flush("F12", "1 0 7 ");
		int v = 0; F13(ref v); Log.N(v); Log.N(F14()); Log.Flush("F13", "15 1 ");
		return Log.sBad;
	}
}
