// expect: 42
// N3 task 1: a GENERIC class implementing a generic interface through its own
// type parameter (`Box<U> : IFaceD<U>`). The class mono `Box$i16` routes its
// template base `IFaceD<U>` through its env to `IFaceD$i16`, so a `Box<int16>`
// used as `IFaceD<int16>` dispatches through the mono itable.
interface IFaceD<T> {
	T GetVal();
}
class Box<U> : IFaceD<U> {
	public U mVal;
	public this(U v) { this.mVal = v; }
	public U GetVal() { return this.mVal; }
}
class Program {
	static int32 Read(IFaceD<int16> d) {
		return (int32)d.GetVal();
	}
	public static int32 Main() {
		Box<int16> b = new Box<int16>(40);
		IFaceD<int16> ifd = b;
		int32 r = (int32)ifd.GetVal() + Read(b) - 38;
		delete b;
		return r;
	}
}
