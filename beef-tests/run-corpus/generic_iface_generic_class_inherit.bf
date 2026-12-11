// expect: 36
// N3 task 1: inherited cases of a generic class on a generic interface.
// (a) interface inheritance: `C<U> : IB<U>` with `IB<T> : IA<T>` — the class
//     mono `C$i16` reaches `IA$i16` through the mono link `IB$i16 -> IA$i16`.
// (b) implementation inheritance: `D<U> : Base<U>, IA<U>` declares no `GetA`;
//     the slot resolves to the method inherited from the generic base mono.
interface IA<T> {
	T GetA();
}
interface IB<T> : IA<T> {
	T GetB();
}
class C<U> : IB<U> {
	U mV;
	public this(U v) { this.mV = v; }
	public U GetA() { return this.mV; }
	public U GetB() { return this.mV + this.mV; }
}
class Base<U> {
	public U mV;
	public U GetA() { return this.mV; }
}
class D<U> : Base<U>, IA<U> {
	public this(U v) { this.mV = v; }
}
class Program {
	public static int32 Main() {
		C<int16> c = new C<int16>(5);
		IB<int16> b = c;
		IA<int16> a = c;
		D<int16> d = new D<int16>(11);
		IA<int16> ad = d;
		// 5 + 10 + 5 + 11 + 5 (is-check) = 36
		int32 r = (int32)b.GetA() + (int32)b.GetB() + (int32)a.GetA() + (int32)ad.GetA();
		if (ad is IA<int16>)
			r += 5;
		delete c;
		delete d;
		return r;
	}
}
