// expect: 0
// N26: cascades on a field (`x..mF = 1`), the `..` argument form (the call
// yields its marked arguments), ReturnValueDiscarded, `var (a, b) = tuple`,
// and a call result used as a receiver is evaluated once.
class Program {
	class Foo {
		public int32 mA;
		public int32 mB;
		public void Bump() { mA += 10; }
	}
	struct Pt { public int32 mX; public int32 mY; public int32 Sum() { return mX + mY; } }
	struct StructA {
		public static int sDiscardCount;
		public void ReturnValueDiscarded() { sDiscardCount++; }
		public void HandleResult() { }
		public StructA Method0(int a) { return .(); }
	}
	static StructA MethodA(int a, float b) { return .(); }
	static int32 sCalls;
	static int32 Twice(int32 x) { sCalls++; return x * 2; }
	static Pt MakePt() { sCalls++; Pt p = default; p.mX = 2; p.mY = 3; return p; }
	static Foo sFoo = new Foo() ~ delete _;
	static Foo GetFoo() { sCalls++; return sFoo; }
	static (int, float) Pair() { return (3, 1.5f); }

	public static int32 Main() {
		int32 bad = 0;
		// Field cascades.
		let f = scope Foo();
		f..mA = 1;
		if (f.mA != 1) { bad |= 1; }
		f..Bump()..mB = 5;
		if (f.mA != 11 || f.mB != 5) { bad |= 2; }
		Foo g = f..mB = 7;
		if (g != f || f.mB != 7) { bad |= 4; }
		Pt p = default;
		p..mX = 3;
		if (p.mX != 3) { bad |= 8; }
		Foo h = scope Foo()..mA = 4;
		if (h.mA != 4) { bad |= 16; }
		// ReturnValueDiscarded and `..` arguments (upstream Cascades.bf).
		MethodA(1, 1.2f);
		if (StructA.sDiscardCount != 1) { bad |= 32; }
		StructA sa = .();
		sa.Method0(1)..Method0(2).HandleResult();
		if (StructA.sDiscardCount != 2) { bad |= 64; }
		int a = MethodA(.. 12, 2.3f);
		if (StructA.sDiscardCount != 3 || a != 12) { bad |= 128; }
		var (b, c) = MethodA(.. 12, .. 2.3f);
		if (StructA.sDiscardCount != 4 || b != 12 || c != 2.3f) { bad |= 256; }
		var d = MethodA(.. 12, .. 2.3f);
		if (StructA.sDiscardCount != 5 || d != (12, 2.3f)) { bad |= 512; }
		int32 x = 4;
		int32 y = Twice(.. x);
		if (y != 4 || sCalls != 1 || x != 4) { bad |= 1024; }
		// A call result as a receiver runs once.
		if (MakePt().Sum() != 5 || sCalls != 2) { bad |= 2048; }
		GetFoo().Bump();
		if (sCalls != 3 || sFoo.mA != 10) { bad |= 4096; }
		// Tuple destructuring.
		var (u, w) = Pair();
		let (i, j) = (1, 2);
		if (u != 3 || w != 1.5f || i + j != 3) { bad |= 8192; }
		return bad;
	}
}
