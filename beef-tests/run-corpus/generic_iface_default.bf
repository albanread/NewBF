// expect: 7
// GI-T3 (generic-interfaces.md §4 #8, Seam F): a default-bodied method of a
// generic interface, emitted at the mono id, dispatched through an
// `IFaceX<int16>` value. `A` keeps the default (4); `B` overrides it (3).
interface IFaceX<T> {
	T Get();
	int32 Twice() { return 4; }
}
class A : IFaceX<int16> {
	public int16 Get() { return 1; }
}
class B : IFaceX<int16> {
	public int16 Get() { return 2; }
	public int32 Twice() { return 3; }
}
class Program {
	public static int32 Main() {
		A a = new A();
		B b = new B();
		IFaceX<int16> x = a;
		IFaceX<int16> y = b;
		int32 r = x.Twice() + y.Twice();
		delete a;
		delete b;
		return r;
	}
}
