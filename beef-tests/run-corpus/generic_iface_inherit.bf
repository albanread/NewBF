// expect: 5
// GI-T3 (generic-interfaces.md §4 #5): `IB<T> : IA<T>`; an `IA<int16>`
// method called through an `IB<int16>` value (Seam C': IA$i16 is composed into
// C's vtable because the mono link IB$i16 -> IA$i16 reaches iface_bases[C]).
interface IA<T> {
	T GetA();
}
interface IB<T> : IA<T> {
	T GetB();
}
class C : IB<int16> {
	public int16 GetA() { return 2; }
	public int16 GetB() { return 3; }
}
class Program {
	public static int32 Main() {
		C c = new C();
		IB<int16> b = c;
		IA<int16> a = c;
		int32 r = (int32)b.GetA() + (int32)b.GetB() - (int32)a.GetA() + (int32)a.GetA();
		delete c;
		return r;
	}
}
