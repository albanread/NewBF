// expect: 0
// N13: a delegate or `function` value is callable by name: an inline
// `delegate R(P)` local or parameter, a local function that returns an
// `Action`, kept in a `var`, and `uint8(x)` as a cast.
class Program {
	static int sA = 0;
	static int CallIt(delegate int(int a) dlg, int v) { return dlg(v); }
	static int CallFn(function int(int a) fn, int v) { return fn(v); }
	static int Twice(int x) { return x * 2; }
	public static int32 Main() {
		int32 bad = 0;
		int m = 100;
		delegate int(ref int a, ref int b) dlg = scope [&] (a, b) =>
		{
			a += 20;
			b += 30;
			m++;
			return m + a + b;
		};
		int ta = 8;
		int tb = 9;
		if (dlg(ref ta, ref tb) != 101 + 28 + 39) { bad += 1; }
		if (ta != 28 || tb != 39 || m != 101) { bad += 2; }
		if (CallIt(scope (x) => x + 1, 4) != 5) { bad += 4; }
		if (CallFn(=> Twice, 4) != 8) { bad += 8; }

		Action Outer()
		{
			return new () => { sA += 10; };
		}
		var act = Outer();
		act();
		delete act;
		if (sA != 10) { bad += 16; }

		uint32 v = 0xAB000000;
		int r = uint8((v & 0xFF000000) >> 24);
		if (r != 0xAB) { bad += 32; }
		uint8 lo = uint8(0x1FF);
		if (lo != 0xFF) { bad += 64; }
		return bad;
	}
}
