// NewBF corlib: what an `event` member and an `Event<D>` hold (N4; N46 written
// anew after upstream's Event.bf: BeefLibs, MIT, Copyright (c) 2019 BeefyTech
// LLC). The compiler gives `Event<D>` this type, and calls the methods below
// with the event's address; a delegate is the two words of `MulticastEntry`.
//
// The event owns its delegates. While they are called one may be taken out
// (it is called no more), added (it is called in the same round), or the
// whole event be disposed of, with the object it is in: the round goes on
// over the list, which goes with the last round.
struct MulticastEntry { public void* mCode; public void* mTarget; }

struct MulticastList {
	public MulticastEntry* mItems;
	public int mCount;
	public int mCap;
	// Rounds under way, and what they have put off.
	public int mRounds;
	public int mFront;
	public bool mHoles;
	public bool mDead;
}

struct MulticastRound {
	public MulticastList* mList;
	public int mAt;
	public int mFront;
}

struct Multicast {
	MulticastList* mList;

	public int Count {
		get {
			MulticastList* l = mList;
			if (l == null) { return 0; }
			MulticastEntry* items = l.mItems;
			int n = 0;
			for (int i = 0; i < l.mCount; i++) { if (items[i].mCode != null) { n++; } }
			return n;
		}
	}
	public bool HasListeners { get { return Count != 0; } }
	public bool IsEmpty { get { return Count == 0; } }

	static void Put(Multicast* e, MulticastEntry* f, bool first) {
		MulticastList* l = e.mList;
		if (l == null) {
			l = (MulticastList*)Internal.Malloc(sizeof(MulticastList));
			Internal.MemSet(l, 0, sizeof(MulticastList));
			e.mList = l;
		}
		if (l.mCount == l.mCap) {
			int cap = l.mCap == 0 ? 4 : l.mCap * 2;
			MulticastEntry* items = (MulticastEntry*)Internal.Malloc(cap * sizeof(MulticastEntry));
			if (l.mCount > 0) { Internal.MemCpy(items, l.mItems, l.mCount * sizeof(MulticastEntry)); }
			if (l.mItems != null) { Internal.Free(l.mItems); }
			l.mItems = items;
			l.mCap = cap;
		}
		MulticastEntry* at = l.mItems;
		if (first) {
			Internal.MemMove(at + 1, at, l.mCount * sizeof(MulticastEntry));
			l.mFront++;
		} else {
			at = at + l.mCount;
		}
		*at = *f;
		l.mCount++;
	}
	static void Add(Multicast* e, MulticastEntry* f) { Put(e, f, false); }
	static void AddFront(Multicast* e, MulticastEntry* f) { Put(e, f, true); }

	static int Find(MulticastList* l, MulticastEntry* f) {
		if (l == null) { return -1; }
		MulticastEntry* items = l.mItems;
		for (int i = 0; i < l.mCount; i++) {
			MulticastEntry* x = items + i;
			if (x.mCode != null && Internal.DelegateEquals(x.mCode, x.mTarget, f.mCode, f.mTarget)) { return i; }
		}
		return -1;
	}
	static bool Contains(Multicast* e, MulticastEntry* f) { return Find(e.mList, f) >= 0; }

	static Result<void> Remove(Multicast* e, MulticastEntry* f, bool deleteToo) {
		MulticastList* l = e.mList;
		int at = Find(l, f);
		if (at < 0) { return .Err; }
		MulticastEntry* x = l.mItems;
		x = x + at;
		MulticastEntry was = *x;
		if (l.mRounds > 0) {
			x.mCode = null;
			l.mHoles = true;
		} else {
			l.mCount--;
			Internal.MemMove(x, x + 1, (l.mCount - at) * sizeof(MulticastEntry));
		}
		if (deleteToo) { Drop(&was); }
		return .Ok;
	}
	// (What a lambda holds is its own; a method's object is not.)
	static void Drop(MulticastEntry* x) {
		if (((int)x.mTarget & 1) != 0) { __NewBFLambdaEnd.Free((void*)((int)x.mTarget - 1)); }
	}

	static void Begin(Multicast* e, MulticastRound* r) {
		MulticastList* l = e.mList;
		r.mList = l;
		r.mAt = -1;
		if (l != null) {
			r.mFront = l.mFront;
			l.mRounds++;
		}
	}
	// The next to call; null ends the round.
	static MulticastEntry* Next(MulticastRound* r) {
		MulticastList* l = r.mList;
		if (l == null) { return null; }
		r.mAt += l.mFront - r.mFront + 1;
		r.mFront = l.mFront;
		MulticastEntry* items = l.mItems;
		while (r.mAt < l.mCount) {
			MulticastEntry* x = items + r.mAt;
			if (x.mCode != null) { return x; }
			r.mAt++;
		}
		r.mList = null;
		l.mRounds--;
		if (l.mRounds > 0) { return null; }
		if (l.mDead) {
			Free(l);
		} else if (l.mHoles) {
			int n = 0;
			for (int i = 0; i < l.mCount; i++) { if (items[i].mCode != null) { items[n] = items[i]; n++; } }
			l.mCount = n;
			l.mHoles = false;
		}
		return null;
	}

	static void Free(MulticastList* l) {
		if (l.mItems != null) { Internal.Free(l.mItems); }
		Internal.Free(l);
	}
	static void Dispose(Multicast* e) {
		MulticastList* l = e.mList;
		e.mList = null;
		if (l == null) { return; }
		for (int i = 0; i < l.mCount; i++) {
			MulticastEntry* x = l.mItems;
			x = x + i;
			MulticastEntry was = *x;
			x.mCode = null;
			if (was.mCode != null) { Drop(&was); }
		}
		if (l.mRounds > 0) { l.mDead = true; } else { Free(l); }
	}
}
