// expect: 0
// N20: `: base(args)` and `: this(args)` run before the constructor body (they
// were parsed and dropped). A chained constructor runs the base constructors
// itself, so `new` does not also run the parameterless ones; value structs too.
class Program {
	static int sLog;
	class A { public int mA; public this() { mA = 1; sLog = sLog * 10 + 1; } public this(int a) { mA = a; sLog = sLog * 10 + 2; } }
	class B : A { public int mB; public this() { mB = 3; } public this(int a, int b) : base(a) { mB = b; } public this(int b) : this(b, b + 1) { mB += 100; } }
	class C : B { public this() : base(7) { } }
	public static int32 Main() {
		int bad = 0;
		B b0 = scope .();
		if (b0.mA != 1 || b0.mB != 3 || sLog != 1) { bad |= 1; }
		sLog = 0;
		B b1 = scope .(4, 5);
		if (b1.mA != 4 || b1.mB != 5 || sLog != 2) { bad |= 2; }
		sLog = 0;
		B b2 = scope .(6);
		if (b2.mA != 6 || b2.mB != 107 || sLog != 2) { bad |= 4; }
		sLog = 0;
		C c = scope .();
		if (c.mA != 7 || c.mB != 108 || sLog != 2) { bad |= 8; }
		bad |= SProgram.Check();
		return (int32)bad;
	}
}
class SProgram {
	struct D { public int mA = 5; public this() {} public this(int a) { mA = a; } }
	struct E : D { public int mB = 6; public this() {} public this(int b) : base(b) { mB = b; } }
	public static int Check() {
		E e = .();
		E e2 = .(9);
		return (e.mA == 5 && e.mB == 6 && e2.mA == 9 && e2.mB == 9) ? 0 : 16;
	}
}
