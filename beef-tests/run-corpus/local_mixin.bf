// expect: 0
// N15: a mixin declared in a method. A param the body assigns, bound to a
// caller local, writes through to it (upstream substitutes the argument); the
// body may call a local function and another local mixin.
class Program {
	public static int32 Main() {
		int32 bad = 0;
		int a = 1;
		int b = 2;
		void FuncA() { a += 100; }
		mixin MixA(var refVal)
		{
			refVal += 10;
			FuncA();
			MixB!();
		}
		mixin MixB() { b += 20; }
		mixin Twice(int v) { v * 2 }
		MixA!(b);
		if (a != 101) { bad += 1; }
		if (b != 32) { bad += 2; }
		int c = 5;
		MixA!(c);
		if (c != 15 || a != 201 || b != 52) { bad += 4; }
		if (Twice!(c) != 30) { bad += 8; }
		return bad;
	}
}
