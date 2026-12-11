// expect: 0
// N21: a type argument is inferred from a call argument `recv.M()` by M's
// return type (upstream Constraints.bf:45 passes `param1.GetEnumerator()`).
class Program {
	class Box { public int16 mV = 7; public int16 Get() { return mV; } public Box Self() { return this; } }
	static int SizeOf<T>(T v) { return sizeof(T); }
	static T Id<T>(T v) { return v; }
	public static int32 Main() {
		int bad = 0;
		Box b = scope .();
		if (SizeOf(b.Get()) != 2) { bad |= 1; }
		if (Id(b.Self()).Get() != 7) { bad |= 2; }
		List<int> l = scope .();
		l.Add(3);
		if (SizeOf(l.Get(0)) != 8) { bad |= 4; }
		return (int32)bad;
	}
}
