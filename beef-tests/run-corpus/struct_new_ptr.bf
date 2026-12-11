// expect: 0
// N12: `new S()` / `scope S()` of a value struct is an `S*` (upstream's
// meaning): the constructed value (field initializers, constructor) in a heap
// block that `delete` frees, or in a stack slot; `p.mA` reaches through it.
// Also `S { mA = 2 }`: a bare struct name with an initializer.
using System;
struct Pt {
	public int32 mX = 3;
	public int32 mY;
	public this() { mY = 4; }
	public this(int32 x, int32 y) { mX = x; mY = y; }
}
struct Box { public Pt mP; }
class Program {
	static void Bump(Pt* p) { p.mX += 100; }
	public static int32 Main() {
		int32 bad = 0;
		Pt* a = new Pt();
		if (a.mX != 3 || a.mY != 4) { bad += 1; }
		a.mX += 5;
		Bump(a);
		if (a.mX != 108) { bad += 2; }
		delete a;
		var b = scope Pt(7, 8);
		b.mY = 9;
		if (b.mX + b.mY != 16) { bad += 4; }
		var bx = scope Box();
		bx.mP = Pt(1, 2);
		if (bx.mP.mY != 2) { bad += 8; }
		Pt c = Pt { mY = 2 };
		if (c.mX != 3 || c.mY != 2) { bad += 16; }
		return bad;
	}
}
