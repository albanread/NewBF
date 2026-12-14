// NewBF corlib — HashSet<T> (N7). The API follows upstream Beef's
// System.Collections.HashSet (BeefLibs, MIT, Copyright (c) 2019 BeefyTech
// LLC): Add (false when already present) / Contains / Remove / Clear /
// Count, and `foreach` over the elements in the order they were added, a
// removed one's place going to the next. The implementation is our own, as
// Dictionary's is: `GetHashCode()` to place, `==` to match.
class HashSet<T> {
	public typealias Enumerator = HashSetEnumerator<T>;
	T* mItems;
	int32* mHash;      // of the entry there, or -1: free
	int32* mNext;      // the next entry of its bucket, or of the free ones
	int32* mHead;      // the first entry of each bucket, or -1
	int32 mFree;       // the first free entry, or -1
	int32 mUsed;       // entries, with the free ones
	int32 mCount;
	int32 mCap;        // a power of two

	public this() {
		this.Alloc(8);
	}
	public ~this() {
		Internal.Free(this.mItems);
		Internal.Free(this.mHash);
	}

	void Alloc(int32 cap) {
		this.Places(cap);
		this.mItems = Internal.Malloc(cap * strideof(T));
		this.mCount = 0;
		this.mUsed = 0;
		this.mFree = -1;
	}

	void Places(int32 cap) {
		this.mCap = cap;
		this.mHash = Internal.Malloc(cap * 12);
		this.mNext = this.mHash + cap;
		this.mHead = this.mNext + cap;
		for (int32 i < cap) { this.mHead[i] = -1; }
	}
	[Inline]
	int32 Hashed(int h) { return (int32)((h ^ (h >> 16) ^ (h >> 32)) & 0x7FFFFFFF); }

	int Find(T item) {
		int32 h = this.Hashed(item.GetHashCode());
		int32 i = this.mHead[h & (this.mCap - 1)];
		while (i >= 0) {
			if (this.mHash[i] == h && this.mItems[i] == item) { return i; }
			i = this.mNext[i];
		}
		return -1;
	}

	// (No entry is free when it grows.)
	void Grow() {
		int32* oldHash = this.mHash;
		int32 used = this.mUsed;
		this.Places(this.mCap * 2);
		for (int32 i < used) {
			int32 h = oldHash[i];
			int32 b = h & (this.mCap - 1);
			this.mHash[i] = h;
			this.mNext[i] = this.mHead[b];
			this.mHead[b] = i;
		}
		Internal.Free(oldHash);
		T* items = Internal.Malloc(this.mCap * strideof(T));
		Internal.MemCpy(items, this.mItems, used * strideof(T));
		Internal.Free(this.mItems);
		this.mItems = items;
	}

	// A place for an entry of hash `h`, in its bucket.
	int32 Link(int32 h) {
		int32 i = this.mFree;
		if (i >= 0) {
			this.mFree = this.mNext[i];
		} else {
			if (this.mUsed == this.mCap) { this.Grow(); }
			i = this.mUsed;
			this.mUsed = i + 1;
		}
		int32 b = h & (this.mCap - 1);
		this.mHash[i] = h;
		this.mNext[i] = this.mHead[b];
		this.mHead[b] = i;
		this.mCount = this.mCount + 1;
		return i;
	}

	// The entry `i` is free, the first to be taken again.
	void Unlink(int32 i) {
		int32 b = this.mHash[i] & (this.mCap - 1);
		if (this.mHead[b] == i) {
			this.mHead[b] = this.mNext[i];
		} else {
			int32 k = this.mHead[b];
			while (this.mNext[k] != i) { k = this.mNext[k]; }
			this.mNext[k] = this.mNext[i];
		}
		this.mHash[i] = -1;
		this.mNext[i] = this.mFree;
		this.mFree = i;
		this.mCount = this.mCount - 1;
		if (this.mCount == 0) { this.mUsed = 0; this.mFree = -1; }
	}

	void Insert(T item) {
		int32 i = this.Link(this.Hashed(item.GetHashCode()));
		this.mItems[i] = item;
	}

	public int Count { get { return this.mCount; } }
	public bool IsEmpty { get { return this.mCount == 0; } }

	// N43: where `item` is, or where it now stands.
	public bool TryAdd(T item, out T* entryPtr) {
		bool added = this.Add(item);
		entryPtr = &this.mItems[this.Find(item)];
		return added;
	}
	// N47: the same, by the name that upstream has for it too.
	public bool Add(T item, out T* entryPtr) { return this.TryAdd(item, out entryPtr); }
	// N47: true when no item equals `item`: the place is the caller's to fill in
	// with an equal one.
	public bool TryAddAlt<A>(A item, out T* entryPtr) {
		int32 h = this.Hashed(item.GetHashCode());
		int32 i = this.mHead[h & (this.mCap - 1)];
		while (i >= 0) {
			if (this.mHash[i] == h && this.mItems[i] == item) { entryPtr = this.mItems + i; return false; }
			i = this.mNext[i];
		}
		i = this.Link(h);
		this.mItems[i] = default(T);
		entryPtr = this.mItems + i;
		return true;
	}
	public Result<T> GetAndRemove(T item) {
		int i = this.Find(item);
		if (i < 0) { return .Err; }
		this.Unlink((int32)i);
		return .Ok(this.mItems[i]);
	}
	/// Takes out those that `match`, and says how many they were.
	public int32 RemoveWhere(delegate bool(T item) match) {
		int32 gone = 0;
		for (int32 i < this.mUsed) {
			if (this.mHash[i] >= 0 && match(this.mItems[i])) {
				this.Unlink(i);
				gone++;
			}
		}
		return gone;
	}
	public void CopyTo(T[] array) { this.CopyTo(array, 0); }
	public void CopyTo(T[] array, int32 arrayIndex) {
		int to = arrayIndex;
		for (int32 i < this.mUsed) {
			if (this.mHash[i] >= 0) { array[to] = this.mItems[i]; to++; }
		}
	}

	// N40: by a value of another type that has the same hash and compares
	// with `T` (a `StringView` for a `String`).
	int FindAlt<A>(A item) {
		int32 h = this.Hashed(item.GetHashCode());
		int32 i = this.mHead[h & (this.mCap - 1)];
		while (i >= 0) {
			if (this.mHash[i] == h && this.mItems[i] == item) { return i; }
			i = this.mNext[i];
		}
		return -1;
	}
	public bool ContainsAlt<A>(A item) { return this.FindAlt<A>(item) >= 0; }
	public Result<T> GetAndRemoveAlt<A>(A item) {
		int i = this.FindAlt<A>(item);
		if (i < 0) { return .Err; }
		this.Unlink((int32)i);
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
		this.Unlink((int32)i);
		return true;
	}
	public void Clear() {
		for (int32 i < this.mCap) { this.mHead[i] = -1; }
		this.mCount = 0;
		this.mUsed = 0;
		this.mFree = -1;
	}

	public HashSetEnumerator<T> GetEnumerator() {
		HashSetEnumerator<T> e = ?;
		e.mItems = this.mItems;
		e.mHash = this.mHash;
		e.mUsed = this.mUsed;
		e.mIndex = -1;
		return e;
	}
}

struct HashSetEnumerator<T> : IEnumerator<T> {
	public T* mItems;
	public int32* mHash;
	public int mUsed;
	public int mIndex;

	public bool MoveNext() {
		this.mIndex = this.mIndex + 1;
		while (this.mIndex < this.mUsed && this.mHash[this.mIndex] < 0) {
			this.mIndex = this.mIndex + 1;
		}
		return this.mIndex < this.mUsed;
	}
	public Result<T> GetNext() {
		if (this.MoveNext()) { return .Ok(this.Current); }
		return .Err;
	}
	public T Current { get { return this.mItems[this.mIndex]; } }
	public void Dispose() { }
}

extension HashSet<T> where T : delete {
	// N47: its items are deleted, and it is empty.
	public void ClearAndDelete() {
		for (var item in this) { delete item; }
		this.Clear();
	}
}
