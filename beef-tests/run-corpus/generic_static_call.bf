// expect: 19
// N6: two generic-monomorph gaps found while making generic generators work.
// (1) A generic method whose signature/body names a generic type of its own
//     `T` (`static G<T> Mk<T>(T v)`) — the `G<int64>` monomorph is collected
//     under the method's env (it used to be the `Ptr` fallback).
// (2) A qualified static call on an instantiation, `Box<int32>.Make(5)`.
struct G<T> {
	public T mA;
	public int32 mS;
	public T Get() { return mA; }
	public bool Next() mut { mS++; return mS < 3; }
}

class Box<T> {
	public static G<T> Make(T a) { G<T> e = .(); e.mA = a; e.mS = 0; return e; }
	public static int32 Rounds() { return 2; }
}

class Program {
	public static G<T> Mk<T>(T v) { G<T> g = .(); g.mA = v; g.mS = 0; return g; }

	public static int32 Main() {
		var a = Mk<int32>(3);
		var b = Mk<int64>(2);
		int64 big = b.Get() + b.Get();                 // 4
		var e = Box<int32>.Make(5);
		int32 n = 0;
		while (e.Next()) n++;                          // 2
		return a.Get() + (int32)big + n + Box<int32>.Rounds() + e.Get() + 3;   // 3+4+2+2+5+3
	}
}
