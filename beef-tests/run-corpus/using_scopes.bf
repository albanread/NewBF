// expect: 0
// N37: `using (let r = …)` makes its resource and disposes of it on every way
// out (only its body ran); destructors, defers, flags, casts, fixed arrays.
using System;
using System.Collections;
class Rs : IDisposable { public int id; public static String sLog = new .() ~ delete _; public this(int i) { id = i; } public void Dispose() { sLog.Append('D'); sLog.Append(id); } public ~this() { sLog.Append('~'); sLog.Append(id); } }
struct Sd : IDisposable { public int id; public this(int i) { id = i; } public void Dispose() { Rs.sLog.Append('s'); Rs.sLog.Append(id); } }
class Par { public int a = 1; public this() { Init(); } public virtual void Init() { a = 2; } } class Chi : Par { public int b = 5; public override void Init() { a = b; b = 6; } }
class Ctr { public static int sCalls; public int X { get { sCalls++; return 3; } } public int[] Arr() { sCalls++; return null; } }
struct Mx { public float[4] m; public this() { m = default; m[0] = 1; } public float this[int i] { get { return m[i]; } set mut { m[i] = value; } } public static Mx operator*(Mx a, Mx b) { Mx r = .(); for (int i < 4) r[i] = a[i] * b[i] + 1; return r; } }
enum E1 { A, B, C; public E1 Next() { return (E1)(((int)this + 1) % 3); } } [Flags] enum F1 { None = 0, X = 1, Y = 2, Z = 4, XY = X | Y }
class Program {
	static int32 sBad = 0;
	static void T(StringView n, bool ok) { if (ok) return; sBad++; Console.WriteLine("BAD {}", n); }
	static void Log(StringView n, StringView w) { if (Rs.sLog != scope String(w)) Console.WriteLine("BAD {} {}", n, Rs.sLog); Rs.sLog.Clear(); }
	static int Ex(int x) { let a = scope Rs(1); if (x > 0) { let b = scope Rs(2); if (x > 1) return b.id; } let c = scope Rs(3); return c.id; }
	static int Us() { using (let a = scope Rs(4)) { using (var s = Sd(5)) { return 9; } } }
	static void Brk() { for (int i < 3) { let r = scope Rs(i); defer Rs.sLog.Append('d'); if (i == 0) continue; if (i == 1) break; } }
	static Rs Make(int i) { return new Rs(i); }
	static int32 Main() {
		Ex(0); Log("ex0", "~3~1"); Ex(1); Log("ex1", "~2~3~1"); Ex(2); Log("ex2", "~2~1"); T("us", Us() == 9); Log("us", "s5D4~4"); Brk(); Log("brk", "d~0d~1");
		{ Rs r = Make(7); defer delete r; Rs.sLog.Append('x'); } Log("dd", "x~7"); { Rs r = scope Rs(1); r = scope Rs(2); } Log("rebind", "~2~1"); { for (int i < 2) { scope:: Rs(i + 5); } Rs.sLog.Append('|'); } T("scope::", Rs.sLog == "|");
		Rs.sLog.Clear();
		let ch = scope Chi(); T("virt ctor", ch.a == 5 && ch.b == 6);
		let ct = scope Ctr(); int v = ct.X + ct.X; T("calls", Ctr.sCalls == 2 && v == 6);
		if (ct.X > 1 && ct.X < 5) v = 0; T("calls2", Ctr.sCalls == 4);
		ct.Arr(); T("calls3", Ctr.sCalls == 5);
		switch (ct.X) { case 1: case 2: v = 1; case 3: v = 3; } T("calls4", Ctr.sCalls == 6 && v == 3);
		Mx a = .(); a[1] = 3; a[1] += 2; Mx b = a * a; T("mx", b[0] == 2 && b[1] == 26 && b[2] == 1 && a[1] == 5); Mx c = b; c[0] = 0; T("mxc", b[0] == 2);
		E1 e = .C; T("next", e.Next() == .A && E1.A.Next() == .B);
		F1 f = .XY; T("fl", f == (.X | .Y) && f.HasFlag(.X) && !f.HasFlag(.Z));
		f ^= .X; T("fl2", f == .Y && (f | .Z) == (F1)6);
		String s = scope .(); e.ToString(s); s.Append(','); f.ToString(s); T("es", s == "C,Y");
		T("enum cmp", E1.A < E1.B && e > .A);
		int64 l = int32.MaxValue; l++; T("l", l == 2147483648);
		int32 w = (int32)l; T("w", w == int32.MinValue);
		T("hex", 0xFFu == 255 && 0b1010 == 10 && 1_000 == 1000);
		T("ch", "a\tb".Length == 3 && '\n' == (char8)10);
		T("minmax", uint8.MaxValue == 255 && int16.MinValue == -32768 && Math.Max(3, 4) == 4 && Math.Abs(-2.5f) == 2.5f);
		double d = 10; d %= 3; T("fmod", d == 1);
		T("divneg", -7 / 2 == -3 && 7 / -2 == -3 && 7 % -3 == 1);
		T("nan", !(Float.NaN == Float.NaN));
		var (p, q) = (1, 2); (p, q) = (q, p); T("tswap", p == 2 && q == 1);
		int[3] z = .(1, 2, 3); var z2 = z; z2[0] = 9; T("fx", z[0] == 1 && z.Count == 3);
		int sum = 0; for (var x in ref z) { x *= 2; } for (let x in z) sum += x; T("fxr", sum == 12);
		int[2][2] mm = .(.(1, 2), .(3, 4)); mm[1][0] = 7; T("mm", mm[1][0] == 7 && mm[0][1] == 2);
		return sBad;
	}
}
