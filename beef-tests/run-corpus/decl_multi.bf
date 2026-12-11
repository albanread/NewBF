// expect: 65
// N6: multi-declarator fields and locals keep every name
// (`int32 mA, mB = 5;`, `static int32 sX = 1, sY = 2;`, `int32 a, b;`,
// `int32 c = 3, d = 4;`), and non-constant static initializers run once
// before Main, in declaration order (`sFirst` sees `sCalls` = 0 → 10;
// `sSecond` = 20 + sFirst).
class C {
	public int32 mA, mB = 5;
	public static int32 sX = 1, sY = 2;
}
class Program {
	static int32 sCalls = 0;
	static int32 Next() { sCalls++; return sCalls * 10; }
	static int32 sFirst = Next();
	static int32 sSecond = Next() + sFirst;
	public static int32 Main() {
		int32 a, b;
		a = 1; b = 2;
		int32 c = 3, d = 4;
		C o = new C();
		o.mA = 7;
		int32 r = a + b + c + d + o.mA + o.mB + C.sX + C.sY;   // 25
		delete o;
		if (sCalls != 2) { return -1; }
		return r + sFirst + sSecond;                            // 25 + 10 + 30
	}
}
