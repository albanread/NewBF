// expect: 0
// N34: member declarations inside an initializer make an anonymous subtype
// of the base, struct or class, whose constructor takes the base's
// arguments. Entries follow the members: a block entry runs with `_` the new
// object, the others set fields, call setters or `Add`, all in order.
using System;
using System.Collections;

class Program {
	struct Pt {
		public int mA;
		public this(int a) { mA = a; }
		public this(int a, int b) { mA = a * b; }
		public int Twice() => mA * 2;
	}

	class Shape {
		public int mSides;
		public String mLog = new .() ~ delete _;
		public this(int sides = 3) { mSides = sides; }
		public virtual int Area(int k) { return k; }
		public int Score() { return Area(10) + mSides; }
	}

	static int sBase = 7;

	public static int32 Main() {
		int32 bad = 0;

		// A struct base, constructed with arguments.
		var sc = Pt(456)
			{
				public int mB = 567;

				{
					_.mB += 1000;
				},
				mB += 10000
			};
		if (sc.mA != 456 || sc.mB != 11567 || sc.Twice() != 912) { bad |= 1; }
		var two = Pt(6, 7) { public int mC = 1; { _.mC += _.mA; } };
		if (two.mA != 42 || two.mC != 43) { bad |= 2; }

		// Members, then Add entries (one a cast), on a generic base.
		List<int> list = scope List<int>()
			{
				(int, float) GetTuple() => default;
				int Extra(int a) { return a + 1; }

				5,
				(sBase),
				(.)9
			};
		if (list.Count != 3 || list[0] + list[1] + list[2] != 21) { bad |= 4; }

		// A class base with arguments and an override.
		Shape sh = scope Shape(4)
			{
				public int mScale = 5;
				public override int Area(int k) { return k * mScale + sBase; }

				{
					_.mScale = 6;
					for (int i < 2) { _.mLog.Append("x"); }
				},
				mSides += 100
			};
		if (sh.Score() != 67 + 104) { bad |= 8; }
		if (sh.mLog != "xx") { bad |= 16; }

		// A block entry needs no members; its locals are its own.
		Shape plain = scope Shape() { { int t = 2; _.mSides += t; }, mSides += 1 };
		if (plain.mSides != 6) { bad |= 32; }
		Shape heap = new Shape(8) { mSides += 1, { _.mSides *= 2; } };
		if (heap.mSides != 18) { bad |= 64; }
		delete heap;
		return bad;
	}
}
