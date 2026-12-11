// expect: 0
// N11: `new .(…)` and `scope .(…)` construct the class named by the target
// type: a typed local, an assignment, a return, an argument. They lowered to
// `undef` before.
using System;
class Box {
	public int32 mV;
	public this() { mV = 1; }
	public this(int32 v) { mV = v; }
}
class Program {
	static Box Make(int32 v) { return new .(v); }
	static int32 Read(Box b) => b.mV;
	public static int32 Main() {
		int32 bad = 0;
		Box a = scope .();
		if (a.mV != 1) bad += 1;
		Box b = new .(5);
		if (b.mV != 5) bad += 2;
		delete b;
		b = Make(7);
		if (b.mV != 7) bad += 4;
		delete b;
		Box c = scope .() { mV = 9 };
		if (c.mV != 9) bad += 8;
		if (Read(scope .(11)) != 11) bad += 16;
		return bad;
	}
}
