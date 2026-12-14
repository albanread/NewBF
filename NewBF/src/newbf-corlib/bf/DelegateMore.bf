// NewBF corlib: what is seldom asked of a delegate and of an event (N47), for
// the checker, which writes `d.GetFuncPtr()` and `for (var f in event)` with
// what is here. Left out of a program that names neither.
struct DelegateParts {
	/// The code of a delegate that has no object and holds nothing: such a one
	/// C can call.
	public static Result<void*> FuncPtr<D>(D of) {
		D d = of;
		MulticastEntry* e = (MulticastEntry*)(void*)&d;
		if (e.mTarget != null) { return .Err; }
		int code = (int)e.mCode;
		return .Ok((void*)(code | 0));
	}
	public static void* Target<D>(D of) {
		D d = of;
		MulticastEntry* e = (MulticastEntry*)(void*)&d;
		return (void*)((int)e.mTarget & ~1);
	}
}

/// The delegates of an event, one after the other: a round, as a call of it is.
struct EventItems<D> {
	MulticastRound mRound;
	D mCurrent;
	public this(void* event) {
		this = default;
		Multicast.Begin((Multicast*)event, &mRound);
	}
	public EventItems<D> GetEnumerator() { return this; }
	public bool MoveNext() mut {
		MulticastEntry* e = Multicast.Next(&mRound);
		if (e == null) { return false; }
		mCurrent = *(D*)(void*)e;
		return true;
	}
	public D Current { get { return mCurrent; } }
	// (After a `break`.)
	public void Dispose() mut {
		if (mRound.mList != null) {
			mRound.mAt = mRound.mList.mCount;
			Multicast.Next(&mRound);
		}
	}
}
