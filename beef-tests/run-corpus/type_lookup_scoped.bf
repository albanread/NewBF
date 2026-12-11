// expect: 0
// N15: same-named nested types are told apart. A type name resolves from the
// current type outward: its nested types, its bases' (non-private) nested
// types, the enclosing type's, then the top level.
using System;
class Pt { public int mTop = 7; }
class Outer {
	public struct Pt { public int32 mX; public int32 mY; public int32 Sum() { return mX + mY; } }
	public enum Mode { A = 3, B = 4; public int32 Twice() { return (int32)this * 2; } }
	public static int32 Make() { Pt p = .(); p.mX = 2; p.mY = 5; return p.Sum(); }
	public static int32 ModeB() { Mode m = .B; return m.Twice(); }
	public class Inner {
		public struct Pt { public int64 mA; public int64 mB; public int64 mC; }
		public static int64 Make() { Pt p = default; p.mC = 9; return p.mC + sizeof(Pt); }
	}
}
class Other {
	public enum Mode { X, Y, Z; public int32 Twice() { return (int32)this * 20; } }
	public static int32 ModeZ() { Mode m = .Z; return m.Twice(); }
	private class Secret { public int mS = 11; }
	public class Shared { public int mShared = 12; }
}
class Derived : Other {
	public static int UseShared() { Shared s = scope .(); return s.mShared; }
	public static int UsePt() { Pt p = scope .(); return p.mTop; }
}
class Ext { class Secret { public int mE = 13; } }
extension Ext {
	public static int Get() { Secret s = scope .(); return s.mE; }
}
class Program {
	public static int32 Main() {
		int32 bad = 0;
		if (Outer.Make() != 7) { bad += 1; }
		if (Outer.Inner.Make() != 33) { bad += 2; }
		if (Outer.ModeB() != 8) { bad += 4; }
		if (Other.ModeZ() != 40) { bad += 8; }
		if (Derived.UseShared() != 12) { bad += 16; }
		if (Derived.UsePt() != 7) { bad += 32; }
		if (Ext.Get() != 13) { bad += 64; }
		Pt top = scope .();
		if (top.mTop != 7) { bad += 128; }
		return bad;
	}
}
