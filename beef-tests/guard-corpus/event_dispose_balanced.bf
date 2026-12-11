// guard: an event owns the closures subscribed to it. `Dispose` (explicit on
// a local `Event<D>`, by `~ _.Dispose()` on a field, and automatic for an
// `event` member when its object is deleted) frees each closure env and the
// buffer; a bound method subscriber's object is left to its owner. The
// `leakcheck` runner exits 0 iff nothing is live after Main returns.
using System;
delegate void OnInt(int v);
class Counter {
	public int mSum;
	public void Add(int v) { mSum += v; }
}
class Holder {
	public Event<Action> mEvt ~ _.Dispose();
	public event OnInt Changed;
	public int mHits;
	public this() { mEvt += new () => { mHits += 1; }; }
}
class Program {
	public static int32 Main() {
		int k = 4;
		Event<OnInt> e = .();
		e += new (v) => { int z = v + k; };
		Counter c = new Counter();
		e += new => c.Add;
		e(2);
		e.Dispose();
		Holder h = new .();
		h.mEvt();
		h.Changed += new (v) => { int z = v + k; };
		h.Changed(1);
		delete h;
		delete c;
		return 0;
	}
}
