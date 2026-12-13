// NewBF corlib — Multicast: the backing store of an `event` member
// (docs/design/delegates-events.md §2.1, DE-T0).
//
// A growable buffer of `$Func` entries (the 16-byte {code, target} function
// value). It is NOT a List<T>: List hardcodes an 8-byte slot stride, which would
// truncate a 16-byte `$Func`. There is no source surface for a `$Func`-strided
// buffer, so the verbs are HAND-EMITTED in sema (lower.rs `emit_multicast_fns`):
//   Multicast.Add(this, f)     — `e += f`: append, growing the buffer (lazy alloc)
//   Multicast.Remove(this, f)  — `e -= f`: remove the first entry whose code AND
//                                target both equal f's
//   Multicast.Dispose(this)    — free the buffer (run by a heap owner's delete)
// and invoke-all (`e(args)` / `e.Invoke(args)`) is emitted inline at the call
// site. Every verb takes `this` by address: an event is never copied by value.
// A zero Multicast (mItems null, counts 0) is the empty event.
struct Multicast {
	public void* mItems;
	public int mCount;
	public int mCap;

	public int Count { get { return this.mCount; } }
	public bool HasListeners { get { return this.mCount != 0; } }
	public bool IsEmpty { get { return this.mCount == 0; } }
}
