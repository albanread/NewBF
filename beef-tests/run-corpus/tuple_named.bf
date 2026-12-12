// expect: 0
// N30: named tuple elements. A tuple type or literal keeps its element
// names (`(int x, int y)`, `(x: 3, y: 4)`), `t.x` reads (and writes) the
// element it names, the index (`t.0`) still works, and names come with the
// type through `var`, a return type, a parameter, a field and assignment
// between compatible tuples (named to unnamed and back, renamed).
using System;

class Program {
	class Holder {
		public (int lo, int hi) mRange;
	}

	static (int quot, int rem) DivMod(int a, int b) {
		return (a / b, a % b);
	}

	static int Area((int w, int h) size) {
		return size.w * size.h;
	}

	public static int32 Main() {
		int32 bad = 0;

		var point = (x: 3, y: 4);
		if (point.x != 3 || point.y != 4 || point.0 != 3) { bad |= 1; }
		point.x = 10;
		point.y += 5;
		if (point.x != 10 || point.1 != 9) { bad |= 2; }

		let tup0 = (111, 222);
		(int a, int b) tup1 = tup0;
		if (tup1.a != 111 || tup1.b != 222) { bad |= 4; }

		(int32, float) plain = (int32 a, float b)(2, 3.0f);
		if (plain.0 != 2 || plain.1 != 3.0f) { bad |= 8; }
		(int32 i, float f) named = plain;
		if (named.i != 2 || named.f != 3.0f) { bad |= 16; }

		var dm = DivMod(17, 5);
		if (dm.quot != 3 || dm.rem != 2) { bad |= 32; }
		if (DivMod(9, 4).rem != 1) { bad |= 64; }

		if (Area((w: 3, h: 7)) != 21) { bad |= 128; }
		if (Area((2, 5)) != 10) { bad |= 256; }

		Holder ho = scope .();
		ho.mRange = (lo: 1, hi: 8);
		ho.mRange.hi = 9;
		if (ho.mRange.hi - ho.mRange.lo != 8) { bad |= 512; }

		(int x, int y) renamed = (int u, int v)(5, 6);
		if (renamed.x != 5 || renamed.y != 6) { bad |= 1024; }

		if (named != (i: 2, f: 3.0f)) { bad |= 2048; }
		return bad;
	}
}
