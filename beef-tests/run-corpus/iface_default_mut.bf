// expect: 0
// N41: an interface's `mut` method with a body changes the struct it is
// called on (N44: by what only knows the interface), and a `mut` parameter is the caller's variable.
using System;

interface ICount {
	int Add(int n) mut;
	int Peek();
	void Twice(int n) mut { Add(n); Add(n); }
	int PeekTwice() { return Peek() * 2; }
}
interface IStep : ICount {
	void Far(int n) mut { Twice(n * 10); }
}

struct Counter : IStep {
	public int mN;
	public int Add(int n) mut { mN += n; return mN; }
	public int Peek() { return mN; }
}
struct Hidden : IStep {
	public int mA = 10;
	int ICount.Add(int n) mut { mA += n; return mA; }
	int ICount.Peek() { return mA; }
}
class Shared : IStep {
	public int mN;
	public int Add(int n) { mN += n; return mN; }
	public int Peek() { return mN; }
	public int Me() { return Program.Both(this); }
}

class Program {
	static void ByRef<T>(ref T t) where T : IStep { t.Twice(1); t.Far(2); }
	static void Farther<T>(T* t, int n) where T : IStep, struct { t.Far(n); }
	static void ByMut<T>(mut T t, int n) where T : IStep { t.Twice(n); }
	public static int Both<T>(mut T t) where T : IStep { ByMut(mut t, 1); ByMut(mut t, 2); return t.PeekTwice(); }
	static void Set(mut int n, mut Counter c) { n = 8; c.mN = 80; }
	static Shared Make() { return new Shared(); }

	public static int32 Main() {
		int32 bad = 0;
		Counter c = .();
		ByMut(mut c, 3);
		if (c.mN != 6) { bad |= 1; }
		Counter* p = &c;
		Farther(p, 1);
		if (c.mN != 26) { bad |= 2; }
		ByRef(ref c);
		if (c.mN != 68) { bad |= 4; }
		Hidden h = .();
		ByMut(mut h, 5);
		if (h.mA != 20) { bad |= 8; }
		// A box is a copy.
		IStep s = c;
		s.Twice(100);
		if (c.mN != 68 || s.Peek() != 268) { bad |= 16; }
		if (Both(mut c) != 148 || c.mN != 74) { bad |= 32; }
		int n = 1;
		Set(mut n, mut c);
		if (n != 8 || c.mN != 80) { bad |= 64; }
		// Of a class, the object is given, with the word or without it.
		Shared o = scope .();
		if (Both(o) != 12 || Both(mut o) != 24 || o.Me() != 36) { bad |= 128; }
		let m = Make();
		defer delete m;
		if (Both(m) != 12) { bad |= 256; }
		return bad;
	}
}
