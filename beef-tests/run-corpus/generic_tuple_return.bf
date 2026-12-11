// expect: 0
// N18: a generic method whose signature has a concrete tuple type
// (`(int, int) MethodT<T>()`) returns that tuple: the shape is registered
// before the monomorph's signature is recorded. Before, the method built a
// pointer from undef and the call resolved to nothing.
class ClassA {
	public int mA;
	public (int, int) MethodT<T>() {
		return (sizeof(T), mA);
	}
	public int MethodU<T>((int, int) p) => sizeof(T) + p.0 + p.1;
}
class Program {
	public static int32 Main() {
		int32 bad = 0;
		ClassA ca = scope ClassA();
		ca.mA = 30;
		let res2 = ca.MethodT<int32>();
		if (res2.0 != 4 || res2.1 != 30) { bad += 1; }
		if (ca.MethodT<int8>().0 != 1) { bad += 2; }
		if (ca.MethodU<int16>((5, 6)) != 13) { bad += 4; }
		return bad;
	}
}
