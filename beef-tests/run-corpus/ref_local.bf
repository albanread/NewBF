// expect: 0
// N14: `ref T x = ref place;` is a ref local: x aliases the place.
struct SA { public int16 mA = 11; public int16 mB = 22; }
class Program {
	public static int32 Main() {
		int32 bad = 0;
		SA[] arr = scope .[3](.(), .(), .());
		ref SA sa = ref arr[1];
		if (sa.mB != 22) { bad += 1; }
		sa.mA = 5;
		if (arr[1].mA != 5) { bad += 2; }
		int x = 3;
		ref int rx = ref x;
		rx += 4;
		if (x != 7) { bad += 4; }
		return bad;
	}
}
