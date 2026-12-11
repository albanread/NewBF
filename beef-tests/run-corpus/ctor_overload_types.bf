// expect: 0
// N9: constructors overload by parameter types, not only by count (a second
// ctor of the same arity used to be dropped silently), and `s == "lit"`
// compares a String's contents with the literal.
using System;
class Num {
	public int32 mKind;
	public double mVal;
	public this(int32 v) { mKind = 1; mVal = v; }
	public this(double v) { mKind = 2; mVal = v; }
	public this(String s) { mKind = 3; mVal = s.Length; }
	public this(int32 a, int32 b) { mKind = 4; mVal = a + b; }
	public this(double a, int32 b) { mKind = 5; mVal = a * b; }
}
struct Pt {
	public int32 x;
	public this(int32 v) { x = v; }
	public this(bool b) { x = b ? 100 : 200; }
}
class Program {
	public static int32 Main() {
		int32 bad = 0;
		let a = scope Num(3);
		let b = scope Num(2.5);
		let c = scope Num("four");
		let d = scope Num(1, 2);
		let e = scope Num(1.5, 4);
		if (a.mKind != 1 || a.mVal != 3) bad += 1;
		if (b.mKind != 2 || b.mVal != 2.5) bad += 2;
		if (c.mKind != 3 || c.mVal != 4) bad += 4;
		if (d.mKind != 4 || d.mVal != 3) bad += 8;
		if (e.mKind != 5 || e.mVal != 6) bad += 16;
		Pt p = Pt(true);
		Pt q = Pt(7);
		if (p.x != 100 || q.x != 7) bad += 32;
		String s = scope String("abc");
		if (s != "abc" || !(s == "abc") || "abc" != s || s == "abd") bad += 64;
		String t = scope String(s);
		t.ToUpper();
		if (t != "ABC" || s != "abc") bad += 128;
		return bad;
	}
}
