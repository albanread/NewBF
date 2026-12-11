// expect: 0
// N23: a value struct passed where one of its interfaces is expected is boxed
// (copied into a box whose interface slots call the struct's methods), and
// generic type arguments are inferred through an argument's interfaces
// (`IGet<T> g` given a struct implementing `IGet<int32>`) and through a
// `where` clause (`where TL : ISrc<TSource>`). A Dictionary's struct
// enumerator is an `IEnumerator<KeyValuePair<K, V>>`.
using System.Collections;
interface IShape { int Area(); int Scale(int k); }
interface IGet<T> { T Get(); }
interface ISrc<T> { T At(int i); int Len { get; } }
struct Rect : IShape {
	public int mW;
	public int mH;
	public this(int w, int h) { mW = w; mH = h; }
	public int Area() { return mW * mH; }
	public int Scale(int k) { return Area() * k; }
}
struct Cell<T> : IGet<T> {
	public T mV;
	public T Get() { return mV; }
}
struct IntCell : IGet<int32> {
	public int32 mV;
	public int32 Get() { return mV * 2; }
}
class Bag : ISrc<int32> {
	public int32 At(int i) { return (int32)i * 10; }
	public int Len { get { return 3; } }
}
struct Two : ISrc<int32> {
	public int32 At(int i) { return (int32)i + 1; }
	public int Len { get { return 2; } }
}
static class Ext {
	public static TSource SumAll<TL, TSource>(TL l) where TL : ISrc<TSource> where TSource : operator TSource + TSource {
		TSource s = default;
		for (int i < l.Len) { s = s + l.At(i); }
		return s;
	}
}
class Program {
	static int Total(IShape s) { return s.Area() + s.Scale(10); }
	static T Read<T>(IGet<T> g) { return g.Get(); }
	static int Count<T>(IEnumerator<T> e) {
		int n = 0;
		while (e.GetNext() case .Ok) { n++; }
		return n;
	}
	public static int32 Main() {
		int bad = 0;
		Rect r = .(3, 4);
		if (Total(r) != 132) { bad |= 1; }
		// The box is a copy: changing the struct afterwards does not reach it.
		IShape s = r;
		r.mW = 100;
		if (s.Area() != 12 || r.Area() != 400) { bad |= 2; }
		Cell<int32> c = .();
		c.mV = 20;
		IntCell d = .();
		d.mV = 11;
		if (Read(c) + Read(d) != 42) { bad |= 4; }
		Bag b = scope .();
		Two w = .();
		if (Ext.SumAll(b) != 30 || Ext.SumAll(w) != 3) { bad |= 8; }
		Dictionary<int, float> dict = scope .();
		dict[1] = 1.5f;
		dict[2] = 2.5f;
		dict[7] = 3f;
		if (Count(dict.GetEnumerator()) != 3) { bad |= 16; }
		return (int32)bad;
	}
}
