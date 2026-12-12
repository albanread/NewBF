// expect: 0
// N36: two closures of one lambda are equal when they captured equal values;
// `scope::` in an inner block or a loop lives until the method returns, each
// round's object of it; a lambda given to a `delegate R(S, ref T)` parameter
// writes through its `ref`.
using System;
class Program {
	static int sGone;
	class Obj { public int mN; public this(int n) { mN = n; } public ~this() { sGone = sGone * 10 + mN; } }
	struct Pos { public uint32 mA; public uint32 mB; }

	static int Objects() {
		Obj first = null;
		Obj inner = null;
		int sum = 0;
		{ inner = scope:: Obj(9); }
		for (int i = 1; i <= 3; i++) {
			Obj o = scope:: Obj(i);
			if (first == null) { first = o; }
			sum += first.mN;
		}
		if (sGone != 0) { return -1; }
		return sum * 10 + inner.mN;
	}
	static int Move(delegate int(Pos p, ref float goal) move, ref float goal) {
		Pos p = .();
		p.mB = 5;
		return move(p, ref goal);
	}
	struct Summer { public int8 mA = 3; public int mB = 4; public int Sum(int n) => mA + mB + n; }

	public static int32 Main() {
		int32 bad = 0;
		if (Objects() != 39) { bad |= 1; }
		if (sGone != 3219) { bad |= 2; }

		delegate int(int) last = null;
		int distinct = 0;
		int calls = 0;
		for (int i = 0; i < 10; i++) {
			int8 j = (int8)(i / 3);
			delegate int(int) d = scope:: (n) => n + j;
			if (last == null || last != d) { last = d; distinct++; }
			else if (last.GetHashCode() != d.GetHashCode()) { bad |= 4; }
			calls += d(i);
		}
		if (distinct != 4 || calls != 45 + 12) { bad |= 8; }

		float goal = 1;
		int r = Move(scope (p, goal) => { goal += 1; return p.mB; }, ref goal);
		if (r != 5 || goal != 2) { bad |= 16; }
		int add = 3;
		r = Move(scope [&] (p, goal) => { goal += add; return p.mB + add; }, ref goal);
		if (r != 8 || goal != 5) { bad |= 32; }

		Summer s = .();
		delegate int(int) a = scope => s.Sum;
		delegate int(int) b = scope => s.Sum;
		s.mB = 6;
		delegate int(int) c = scope => s.Sum;
		if (a != b || a == c || a(1) != 8 || c(1) != 10) { bad |= 64; }
		return bad;
	}
}
