// expect: 75
// N3 task 1: two-parameter cases of a generic class on a generic interface.
// (a) `Pair<X, Y> : IPair<X, Y>` — both class params flow into a two-param
//     interface mono (`IPair$i16i32`).
// (b) one generic template, two instantiations (`Box<int16>`, `Box<int32>`):
//     each mono routes to its OWN interface mono (`IFaceD$i16`, `IFaceD$i32`),
//     so the two itables stay distinct.
// (c) a generic class mixing a param-routed base with a concrete one
//     (`Tagged<U> : IFaceD<U>, ITag<int8>`).
interface IPair<A, B> {
	A First();
	B Second();
}
interface IFaceD<T> {
	T GetVal();
}
interface ITag<T> {
	T Tag();
}
class Pair<X, Y> : IPair<X, Y> {
	X mX;
	Y mY;
	public this(X x, Y y) { this.mX = x; this.mY = y; }
	public X First() { return this.mX; }
	public Y Second() { return this.mY; }
}
class Box<U> : IFaceD<U> {
	U mVal;
	public this(U v) { this.mVal = v; }
	public U GetVal() { return this.mVal; }
}
class Tagged<U> : IFaceD<U>, ITag<int8> {
	U mVal;
	public this(U v) { this.mVal = v; }
	public U GetVal() { return this.mVal; }
	public int8 Tag() { return 4; }
}
class Program {
	static int32 SumPair(IPair<int16, int32> p) {
		return (int32)p.First() + p.Second();
	}
	public static int32 Main() {
		Pair<int16, int32> p = new Pair<int16, int32>(10, 20);
		Box<int16> b16 = new Box<int16>(7);
		Box<int32> b32 = new Box<int32>(9);
		Tagged<int32> tg = new Tagged<int32>(25);
		IFaceD<int16> d16 = b16;
		IFaceD<int32> d32 = b32;
		IFaceD<int32> dt = tg;
		ITag<int8> tt = tg;
		int32 r = SumPair(p) + (int32)d16.GetVal() + d32.GetVal() + dt.GetVal() + (int32)tt.Tag();
		delete p;
		delete b16;
		delete b32;
		delete tg;
		return r;
	}
}
