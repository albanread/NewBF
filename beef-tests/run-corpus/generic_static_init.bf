// expect: 92
// N7: a non-literal static initializer in a generic type runs once per
// monomorph, before Main; an uninstantiated template runs nothing.
class Counter {
	public static int32 sCalls = 0;
	public static int32 Next(int32 v) { sCalls += 1; return v; }
}
class Box<T> {
	public static int32 sX = Counter.Next(10) + 1;
	public static int32 Get() { return sX; }
}
class Unused<T> {
	public static int32 sY = Counter.Next(1000);
}
class Program {
	public static int32 Main() {
		int32 r = Box<int32>.Get();          // 11
		Box<int32>.sX = 40;
		r += Box<int32>.sX + Box<int64>.sX;  // 40 + 11 → 62
		r += Box<float>.Get();               // 11 → 73
		r += Counter.sCalls * 6 + 1;         // three monomorphs → 18 + 1 → 92
		return r;
	}
}
