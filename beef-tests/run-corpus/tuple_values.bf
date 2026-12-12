// expect: 0
// N29: tuples of values typed only while lowering (`(a, (int64?)3)`,
// `(n.mVal, n, 2.5)`), a tuple type applied as a constructor
// (`(int32 a, float b)(2, 3.0f)`), tuple assignment with declarations and
// a property (`(var v, o.Prop) = …`), and `==` element by element, with a
// class compared through its `operator<=>`.
using System;

class Program {
	class Node { public int mVal; }
	class Same { public static int operator<=>(Self lhs, Self rhs) { return 0; } }
	class Holder {
		public int mA;
		public int Prop { set { mA = value; } }
	}

	public static int32 Main() {
		int32 bad = 0;
		int64 a = 1024;
		let pair = (a, (int64?)3);
		if (pair.0 != 1024 || pair.1 != 3) { bad |= 1; }
		if (pair case (int64 p, int64? q)) {
			if (p != 1024 || q != 3) { bad |= 2; }
		} else { bad |= 2; }

		(int32, float) t1 = (1, 2.0f);
		t1 = (int32 x, float y)(2, 3.0f);
		if (t1.0 != 2 || t1.1 != 3.0f) { bad |= 4; }
		var t3 = (int16 x, bool y)(7, true);
		if (t3.0 != 7 || !t3.1) { bad |= 8; }

		Node n = scope .();
		n.mVal = 5;
		var w = (n.mVal, n, 2.5);
		if (w.0 != 5 || w.1 != n || w.2 != 2.5) { bad |= 16; }

		Holder h = scope .();
		uint8 zz = 202;
		(var v0, h.Prop) = (101, zz);
		if (v0 != 101 || h.mA != 202) { bad |= 32; }
		int k = 0;
		(k, var f) = (9, 1.5f);
		if (k != 9 || f != 1.5f) { bad |= 64; }

		if (!(t1 == (a: 2, b: 3))) { bad |= 128; }
		if (t1 != (2, 3.0f)) { bad |= 256; }
		if (t1 == (2, 4.0f)) { bad |= 512; }
		Same s0 = scope .();
		Same s1 = scope .();
		if (!((s0, 1) == (s1, 1))) { bad |= 1024; }
		if ((n, 1) == (null, 1)) { bad |= 2048; }
		return bad;
	}
}
