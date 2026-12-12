// expect: 0
// N9: a non-constant field initializer declared in an `extension` runs at
// construction (after the primary type's), for classes, derived classes and
// value structs. Before N9 it was silently dropped.
using System;
class Box { public int32 mA = 1; public int32[] mItems = new int32[2]; }
extension Box {
	public int32[] mArr = new int32[4];
	public int32 mB = Seven() + mA;
	static int32 Seven() { return 7; }
}
class Big : Box { public int32 mC = 3; }
extension Big { public int32 mD = mB * 2 + mC; } // N37: mB is not set yet
struct V { public int32 x; }
extension V { public int32 y = Program.Nine(); }
class Program {
	public static int32 Nine() { return 9; }
	public static int32 Main() {
		int32 bad = 0;
		let b = scope Box();
		if (b.mArr == null || b.mArr.Count != 4) bad += 1;
		if (b.mB != 8) bad += 2;
		if (b.mItems.Count != 2) bad += 4;
		let g = scope Big();
		if (g.mD != 3 || g.mArr.Count != 4 || g.mC != 3) bad += 8;
		V v = .();
		if (v.y != 9) bad += 16;
		delete b.mArr; delete b.mItems; delete g.mArr; delete g.mItems;
		return bad;
	}
}
