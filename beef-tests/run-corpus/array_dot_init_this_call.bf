// expect: 0
// N13: `scope .[3](.(), )` target-types each element by the element type
// (a trailing `, ` leaves the remaining elements zeroed), and `s.this(…)`
// runs a value struct's constructor on `s` in place.
struct SA {
	public int16 mA = 11;
	public int16 mB = 22;
	public this() {}
	public this(int16 a) { mA = a; }
}
struct SB {
	int mA;
	int mB;
	public this(int a, int b) { mA = a; mB = b; }
	public int GetA() { return mA; }
	public int Sum() { return mA + mB; }
}
class Program {
	public static int32 Main() {
		int32 bad = 0;
		SA[] arr = scope .[3](.(), );
		if (arr[0].mA != 11 || arr[0].mB != 22 || arr.Count != 3) { bad += 1; }
		if (arr[1].mA != 0 || arr[2].mB != 0) { bad += 2; }
		SA[] arr2 = new .[3](.(5), .(6), .(7));
		if (arr2[0].mA != 5 || arr2[2].mA != 7 || arr2[1].mB != 22) { bad += 4; }
		delete arr2;
		SB sb2;
		sb2.this(100, 200);
		if (sb2.GetA() != 100 || sb2.Sum() != 300) { bad += 8; }
		return bad;
	}
}
