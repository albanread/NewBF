// expect: 0
// N15: a dotted type path names a nested type (`Outer.Inner`, also when its
// simple name is declared twice) or a namespace-qualified one
// (`System.String`). Such a path used to lower as an untyped pointer.
using System;
class Outer {
	public struct Pt { public int32 mX; public int32 mY; }
	public enum Mode { A, B }
	public class Inner { public struct Pt { public int64 mA; public int64 mB; public int64 mC; } }
}
class Program {
	static int32 Sum(Outer.Pt p) { return p.mX + p.mY; }
	public static int32 Main() {
		int32 bad = 0;
		Outer.Pt p = .();
		p.mX = 3; p.mY = 4;
		if (Sum(p) != 7) { bad += 1; }
		Outer.Inner.Pt q = default;
		q.mC = 5;
		if (q.mC + sizeof(Outer.Inner.Pt) != 29) { bad += 2; }
		Outer.Mode m = .B;
		if (m != .B || (int)m != 1) { bad += 4; }
		System.String s = scope .("abc");
		if (s.Length != 3) { bad += 8; }
		return bad;
	}
}
