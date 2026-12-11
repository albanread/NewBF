// expect: 0
// N19: an instance generic call on a receiver whose class is nested in
// another (`ca.MethodT<int32>()`, `ca` an `Outer.ClassA`). Its generic
// methods were never indexed, so the call resolved to nothing (upstream's
// LocalFunctions.bf:310).
class Outer {
	public class ClassA {
		public int mA;
		public int MethodT<T>() => sizeof(T) + mA;
		public T Pick<T>(T a, T b) => mA > 0 ? a : b;
		public class Deeper {
			public int Twice<T>(T x) where T : var => sizeof(T) * 2;
		}
	}
	public static int Run() {
		ClassA ca = scope ClassA();
		ca.mA = 8;
		int bad = 0;
		if (ca.MethodT<int32>() != 12) { bad += 1; }
		if (ca.MethodT<int8>() != 9) { bad += 2; }
		if (ca.Pick<int>(3, 4) != 3) { bad += 4; }
		ClassA.Deeper d = scope ClassA.Deeper();
		if (d.Twice<int16>(5) != 4) { bad += 8; }
		return bad;
	}
}
class Program {
	public static int32 Main() { return (int32)Outer.Run(); }
}
