// NewBF corlib — HashSet<T> (N7). The API follows upstream Beef's
// System.Collections.HashSet (BeefLibs, MIT, Copyright (c) 2019 BeefyTech
// LLC): Add (false when already present) / Contains / Remove / Clear /
// Count, and `foreach` over the elements. The implementation is our own, the
// same open addressing as Dictionary: `GetHashCode()` to place, `==` to match.
class HashSet<T> {
	public typealias Enumerator = HashSetEnumerator<T>;
	T* mItems;
	int32* mState;     // 0 = empty, 1 = full, 2 = removed (tombstone)
	int mCount;
	int mUsed;
	int mCap;

	public this() {
		this.Alloc(8);
	}
	public ~this() {
		Internal.Free(this.mItems);
		Internal.Free(this.mState);
	}

	void Alloc(int cap) {
		this.mCap = cap;
		this.mItems = Internal.Malloc(cap * strideof(T));
		this.mState = Internal.Malloc(cap * 4);
		for (int i = 0; i < cap; i++) {
			this.mState[i] = 0;
		}
		this.mCount = 0;
		this.mUsed = 0;
	}

	int Home(T item) {
		int h = item.GetHashCode();
		h = (h ^ (h >> 16)) % this.mCap;
		if (h < 0) { h = h + this.mCap; }
		return h;
	}

	int Find(T item) {
		int i = this.Home(item);
		for (int n = 0; n < this.mCap; n++) {
			int32 st = this.mState[i];
			if (st == 0) { return -1; }
			if (st == 1 && this.mItems[i] == item) { return i; }
			i = i + 1;
			if (i == this.mCap) { i = 0; }
		}
		return -1;
	}

	void Grow() {
		T* oldItems = this.mItems;
		int32* oldState = this.mState;
		int oldCap = this.mCap;
		this.Alloc(oldCap * 2);
		for (int i = 0; i < oldCap; i++) {
			if (oldState[i] == 1) { this.Insert(oldItems[i]); }
		}
		Internal.Free(oldItems);
		Internal.Free(oldState);
	}

	void Insert(T item) {
		if ((this.mUsed + 1) * 4 > this.mCap * 3) { this.Grow(); }
		int i = this.Home(item);
		while (this.mState[i] == 1) {
			i = i + 1;
			if (i == this.mCap) { i = 0; }
		}
		if (this.mState[i] == 0) { this.mUsed = this.mUsed + 1; }
		this.mState[i] = 1;
		this.mItems[i] = item;
		this.mCount = this.mCount + 1;
	}

	public int Count { get { return this.mCount; } }
	public bool IsEmpty { get { return this.mCount == 0; } }

	// N43: where `item` is, or where it now stands.
	public bool TryAdd(T item, out T* entryPtr) {
		bool added = this.Add(item);
		entryPtr = &this.mItems[this.Find(item)];
		return added;
	}
	public Result<T> GetAndRemove(T item) {
		int i = this.Find(item);
		if (i < 0) { return .Err; }
		this.mState[i] = 2;
		this.mCount = this.mCount - 1;
		return .Ok(this.mItems[i]);
	}
	/// Takes out those that `match`, and says how many they were.
	public int32 RemoveWhere(delegate bool(T item) match) {
		int32 gone = 0;
		for (int i = 0; i < this.mCap; i++) {
			if (this.mState[i] == 1 && match(this.mItems[i])) {
				this.mState[i] = 2;
				this.mCount = this.mCount - 1;
				gone++;
			}
		}
		return gone;
	}
	public void CopyTo(T[] array) { this.CopyTo(array, 0); }
	public void CopyTo(T[] array, int32 arrayIndex) {
		int to = arrayIndex;
		for (int i = 0; i < this.mCap; i++) {
			if (this.mState[i] == 1) { array[to] = this.mItems[i]; to++; }
		}
	}

	// N40: by a value of another type that has the same hash and compares
	// with `T` (a `StringView` for a `String`).
	int FindAlt<A>(A item) {
		int i = item.GetHashCode();
		i = (i ^ (i >> 16)) % this.mCap;
		if (i < 0) { i = i + this.mCap; }
		for (int n = 0; n < this.mCap; n++) {
			int32 st = this.mState[i];
			if (st == 0) { return -1; }
			if (st == 1 && this.mItems[i] == item) { return i; }
			i = i + 1;
			if (i == this.mCap) { i = 0; }
		}
		return -1;
	}
	public bool ContainsAlt<A>(A item) { return this.FindAlt<A>(item) >= 0; }
	public Result<T> GetAndRemoveAlt<A>(A item) {
		int i = this.FindAlt<A>(item);
		if (i < 0) { return .Err; }
		this.mState[i] = 2;
		this.mCount = this.mCount - 1;
		return .Ok(this.mItems[i]);
	}

	public bool Add(T item) {
		if (this.Find(item) >= 0) { return false; }
		this.Insert(item);
		return true;
	}
	public bool Contains(T item) {
		return this.Find(item) >= 0;
	}
	public bool Remove(T item) {
		int i = this.Find(item);
		if (i < 0) { return false; }
		this.mState[i] = 2;
		this.mCount = this.mCount - 1;
		return true;
	}
	public void Clear() {
		for (int i = 0; i < this.mCap; i++) {
			this.mState[i] = 0;
		}
		this.mCount = 0;
		this.mUsed = 0;
	}

	public HashSetEnumerator<T> GetEnumerator() {
		HashSetEnumerator<T> e = ?;
		e.mItems = this.mItems;
		e.mState = this.mState;
		e.mCap = this.mCap;
		e.mIndex = -1;
		return e;
	}
}

struct HashSetEnumerator<T> : IEnumerator<T> {
	public T* mItems;
	public int32* mState;
	public int mCap;
	public int mIndex;

	public bool MoveNext() {
		this.mIndex = this.mIndex + 1;
		while (this.mIndex < this.mCap && this.mState[this.mIndex] != 1) {
			this.mIndex = this.mIndex + 1;
		}
		return this.mIndex < this.mCap;
	}
	public Result<T> GetNext() {
		if (this.MoveNext()) { return .Ok(this.Current); }
		return .Err;
	}
	public T Current { get { return this.mItems[this.mIndex]; } }
	public void Dispose() { }
}
