// expect: 0
// N40: `int IFace.V { … }`, `int IFace.this[int i]` and a method of two
// interfaces beside the type's own of that name are three different ones.
using System;
interface IV { int V { get; } int W { get; set; } int this[int i] { get; } }
interface IW { int V { get; } int F(); }
interface IX { int F(); }
class C : IV, IW, IX {
	public int mB = 2;
	int IV.V { get { return 30; } }
	int IW.V => 31;
	public int V { get { return mB; } }
	int IV.W { get { return 40; } set { mB = value * 10; } }
	public int W { get { return mB; } set { mB = value; } }
	int IV.this[int i] { get { return i * 10; } }
	public int this[int i] { get { return i + mB; } }
	int IW.F() { return 1; }
	int IX.F() { return 2; }
	public int F() => 3;
}
class D : IV {
	int mN = 4;
	int IV.V => mN;
	int IV.W { get { return mN; } set { mN = value; } }
	int IV.this[int i] { get { return i * 100; } }
}
class Program {
	public static int Main() {
		int bad = 0;
		let c = scope C();
		IV v = c;
		IW w = c;
		IX x = c;
		if (c.V != 2 || v.V != 30 || w.V != 31) { bad |= 1; }
		if (c.W != 2 || v.W != 40) { bad |= 2; }
		v.W = 3;
		if (c.mB != 30) { bad |= 4; }
		c.W = 3;
		if (c.mB != 3) { bad |= 8; }
		if (c[3] != 6 || v[3] != 30) { bad |= 16; }
		if (c.F() != 3 || w.F() != 1 || x.F() != 2) { bad |= 32; }
		IV d = scope D();
		d.W = 9;
		if (d.V != 9 || d[2] != 200) { bad |= 64; }
		return bad;
	}
}
