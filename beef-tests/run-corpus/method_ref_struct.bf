// expect: 0
// N18: a bound reference to a struct method. `s.M` binds a copy of `s`;
// `(ref s).M` binds `s` itself.
struct Sp {
	public int32 mA = 10;
	public int16 mB = 200;
	public int MutMethod(int a) mut { mB += 100; return mA + mB + a; }
	public int NonMutMethod(int a) { return mA + mB + a; }
}
struct Big {
	public int32 mA = 10;
	public int16 mB = 200;
	public int64 mC = 300;
	public int64 mD = 400;
	public int MutMethod(int a) mut { mB += 100; return mA + mB + a + (int)mD; }
	public int NonMutMethod(int a) { return mA + mB + a; }
}
class Program {
	static int Call(delegate int(int a) d, int v) { return d(v); }
	public static int32 Main() {
		int32 bad = 0;
		delegate int(int a) dlg;
		Sp v = .();
		dlg = scope => v.MutMethod;
		if (dlg(9) != 319) { bad += 1; }
		if (dlg(9) != 419) { bad += 1; }
		dlg = scope => v.NonMutMethod;
		if (dlg(9) != 219) { bad += 2; }
		if (v.mB != 200) { bad += 4; }
		dlg = scope => (ref v).MutMethod;
		if (dlg(9) != 319) { bad += 8; }
		dlg = scope => (ref v).NonMutMethod;
		if (dlg(9) != 319) { bad += 16; }
		if (v.mB != 300) { bad += 32; }
		Big b = .();
		if (Call(scope => b.MutMethod, 9) != 719) { bad += 64; }
		if (b.mB != 200) { bad += 128; }
		delegate int(int a) h = new => b.NonMutMethod;
		b.mA = 0;
		if (h(1) != 211) { bad += 256; }
		delete h;
		for (int i = 0; i < 3; i++) {
			delegate int(int a) d2 = scope => (ref b).MutMethod;
			d2(0);
		}
		if (b.mB != 500) { bad += 512; }
		return bad;
	}
}
