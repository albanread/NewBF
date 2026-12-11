// expect: 0
// N15: `Event<D>` as a local or field type is the same multicast an `event`
// member is. `e.Dispose()` frees the closures it holds (a bound method's
// object is not its to free) and empties it. A lambda that names a member
// captures `this`.
using System;
delegate void OnInt(int v);
class Counter {
	public int mSum;
	public void Add(int v) { mSum += v; }
}
class Holder {
	public Event<Action> mEvt ~ _.Dispose();
	public Event<OnInt> mInts;
	public int mHits;
	public this() { mEvt += new () => { mHits += 1; }; }
	public ~this() { mInts.Dispose(); }
}
class Program {
	static int total;
	public static int32 Main() {
		int32 bad = 0;
		Event<OnInt> e = .();
		e += new (v) => { total += v; };
		e += new (v) => { total += v * 10; };
		Counter c = scope .();
		e += new => c.Add;
		e(2);
		if (total != 22) { bad += 1; }
		if (c.mSum != 2) { bad += 2; }
		e.Dispose();
		e(5);
		if (total != 22) { bad += 4; }
		Holder h = new .();
		h.mEvt();
		h.mEvt.Invoke();
		if (h.mHits != 2) { bad += 8; }
		h.mInts += new (v) => { total += v; };
		h.mInts(100);
		if (total != 122) { bad += 16; }
		delete h;
		return bad;
	}
}
