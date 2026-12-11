// expect: 7
// GI-T4 (generic-interfaces.md §4 #4): two instantiations of distinct generic
// interfaces on one class are unrelated types with independent itables.
// Distinct method names: no return-type-only overloading.
interface IGetA<T> {
	T A();
}
interface IGetB<T> {
	T B();
}
class Both : IGetA<int16>, IGetB<int32> {
	public int16 A() { return 3; }
	public int32 B() { return 4; }
}
class Program {
	public static int32 Main() {
		Both o = new Both();
		IGetA<int16> a = o;
		IGetB<int32> b = o;
		int32 r = (int32)a.A() + b.B();
		delete o;
		return r;
	}
}
