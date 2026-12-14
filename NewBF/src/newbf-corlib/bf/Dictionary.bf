// NewBF corlib — Dictionary<K, V>: a hash map (N6).
//
// The API follows upstream Beef's System.Collections.Dictionary (BeefLibs,
// MIT, Copyright (c) 2019 BeefyTech LLC): Add / TryAdd / ContainsKey /
// TryGetValue / Remove / Clear / Count / the `this[key]` indexer, and
// `foreach` over the (key, value) pairs in the order they were added, a removed
// one's place going to the next (N43). The pair is
// upstream's named tuple `(K key, V value)` (N36; `KeyValuePair<K, V>` names
// the same type). The implementation is our own: the entries one after
// another in parallel buffers, and the buckets as lists of entry numbers.
// Hashing (N7): `key.GetHashCode()` — the primitive structs', String's,
// a user type's own, or Object's default (the reference) — and `==` for
// equality, as upstream. `Keys` / `Values` are by-value enumerators.
class Dictionary<K, V> {
	// N36: upstream's nested name.
	public typealias Enumerator = DictionaryEnumerator<K, V>;

	K* mKeys;
	V* mValues;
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
	// N47: with room for `capacity` entries.
	public this(int capacity) {
		int32 cap = 8;
		while (cap < capacity) { cap = cap * 2; }
		this.Alloc(cap);
	}
	public ~this() {
		Internal.Free(this.mKeys);
		Internal.Free(this.mValues);
		Internal.Free(this.mHash);
	}

	void Alloc(int32 cap) {
		this.Places(cap);
		this.mKeys = Internal.Malloc(cap * strideof(K));
		this.mValues = Internal.Malloc(cap * strideof(V));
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

	// The entry holding `key`, or -1.
	int Find(K key) {
		int32 h = this.Hashed(key.GetHashCode());
		int32 i = this.mHead[h & (this.mCap - 1)];
		while (i >= 0) {
			if (this.mHash[i] == h && this.mKeys[i] == key) { return i; }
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
		K* keys = Internal.Malloc(this.mCap * strideof(K));
		V* values = Internal.Malloc(this.mCap * strideof(V));
		Internal.MemCpy(keys, this.mKeys, used * strideof(K));
		Internal.MemCpy(values, this.mValues, used * strideof(V));
		Internal.Free(this.mKeys);
		Internal.Free(this.mValues);
		this.mKeys = keys;
		this.mValues = values;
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
	}

	// Insert a key known to be absent.
	int Insert(K key, V value) {
		int32 i = this.Link(this.Hashed(key.GetHashCode()));
		this.mKeys[i] = key;
		this.mValues[i] = value;
		return i;
	}

	public int Count { get { return this.mCount; } }
	public bool IsEmpty { get { return this.mCount == 0; } }

	public bool TryAdd(K key, V value) {
		if (this.Find(key) >= 0) { return false; }
		this.Insert(key, value);
		return true;
	}
	// N38: the places of the key and the value; true when `key` is new (both
	// are then the caller's to fill in, the key with an equal one).
	public bool TryAdd(K key, out K* keyPtr, out V* valuePtr) {
		int i = this.Find(key);
		bool isNew = i < 0;
		if (isNew) { i = this.Insert(key, default(V)); }
		keyPtr = this.mKeys + i;
		valuePtr = this.mValues + i;
		return isNew;
	}

	public void Add(K key, V value) {
		if (!this.TryAdd(key, value)) { Runtime.FatalError("Adding duplicate entry"); }
	}
	public bool ContainsKey(K key) {
		return this.Find(key) >= 0;
	}
	public bool TryGetValue(K key, out V value) {
		int i = this.Find(key);
		if (i < 0) {
			value = default(V);
			return false;
		}
		value = this.mValues[i];
		return true;
	}
	public V GetValueOrDefault(K key) {
		int i = this.Find(key);
		if (i < 0) { return default(V); }
		return this.mValues[i];
	}
	public bool Remove(K key) {
		int i = this.Find(key);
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

	public V this[K key] {
		// N37: a missing key stops the program, as upstream's.
		get { return *this.ref_this(key); }
		set {
			int i = this.Find(key);
			if (i >= 0) {
				this.mValues[i] = value;
			} else {
				this.Insert(key, value);
			}
		}
	}

	// N37: the value's place (upstream's indexer returns `ref TValue`).
	public V* ref_this(K key) {
		int i = this.Find(key);
		if (i < 0) { Runtime.FatalError("Key not found"); }
		return this.mValues + i;
	}

	public KeyEnumerator<K, V> Keys {
		get {
			KeyEnumerator<K, V> e = ?;
			e.mKeys = this.mKeys;
			e.mHash = this.mHash;
			e.mUsed = this.mUsed;
			e.mIndex = -1;
			e.mDict = this;
			return e;
		}
	}
	public ValueEnumerator<K, V> Values {
		get {
			ValueEnumerator<K, V> e = ?;
			e.mValues = this.mValues;
			e.mHash = this.mHash;
			e.mUsed = this.mUsed;
			e.mIndex = -1;
			e.mDict = this;
			return e;
		}
	}

	public DictionaryEnumerator<K, V> GetEnumerator() { return DictionaryEnumerator<K, V>(this); }
	// N38: what `for (var kv in ref dict)` goes through.
	public DictionaryRefEnumerator<K, V> GetRefEnumerator() { return DictionaryRefEnumerator<K, V>(this); }

	// The first full entry after `i`, or the end.
	public int NextSlot(int i) {
		int k = i + 1;
		while (k < this.mUsed && this.mHash[k] < 0) { k = k + 1; }
		return k;
	}
	public bool HasSlot(int i) { return i < this.mUsed; }
	public K SlotKey(int i) { return this.mKeys[i]; }
	public V* SlotValue(int i) { return this.mValues + i; }
	public void RemoveSlot(int i) { this.Unlink((int32)i); }
}

typealias KeyValuePair<K, V> = (K key, V value);

// Top-level (nested generic types are not monomorphized), like ListEnumerator.
// N23: it is an `IEnumerator<(K key, V value)>` too (boxed when passed as
// one), through `GetNext`.
// N38: it reads the dictionary itself, so `@kv.Remove()` works in a loop.
struct DictionaryEnumerator<K, V> : IEnumerator<(K key, V value)> {
	Dictionary<K, V> mDict;
	int mIndex;

	public this(Dictionary<K, V> dict) { mDict = dict; mIndex = -1; }
	public bool MoveNext() mut {
		mIndex = mDict.NextSlot(mIndex);
		return mDict.HasSlot(mIndex);
	}
	public K Key { get { return mDict.SlotKey(mIndex); } }
	public V Value { get { return *mDict.SlotValue(mIndex); } }
	public (K key, V value) Current {
		get {
			(K key, V value) kv = ?;
			kv.key = mDict.SlotKey(mIndex);
			kv.value = *mDict.SlotValue(mIndex);
			return kv;
		}
	}
	public Result<(K key, V value)> GetNext() mut {
		if (!MoveNext()) { return .Err; }
		return .Ok(Current);
	}
	public void SetValue(V value) { *mDict.SlotValue(mIndex) = value; }
	public void Remove() { mDict.RemoveSlot(mIndex); }
	public void Dispose() { }
}

// Upstream's is the tuple `(K key, V* valueRef)`; a NewBF tuple does not keep
// what its pointers point at.
struct KeyRefValuePair<K, V> {
	public K key;
	public V* valueRef;
}

struct DictionaryRefEnumerator<K, V> {
	Dictionary<K, V> mDict;
	int mIndex;

	public this(Dictionary<K, V> dict) { mDict = dict; mIndex = -1; }
	public bool MoveNext() mut {
		mIndex = mDict.NextSlot(mIndex);
		return mDict.HasSlot(mIndex);
	}
	public KeyRefValuePair<K, V> Current {
		get {
			KeyRefValuePair<K, V> kv = ?;
			kv.key = mDict.SlotKey(mIndex);
			kv.valueRef = mDict.SlotValue(mIndex);
			return kv;
		}
	}
	public void Remove() { mDict.RemoveSlot(mIndex); }
	public void Dispose() { }
}

// N40: `for (var v in ref d.Values)`.
struct ValueRefEnumerator<K, V> {
	ValueEnumerator<K, V> mAt;

	public this(ValueEnumerator<K, V> at) { mAt = at; }
	public bool MoveNext() mut { return mAt.MoveNext(); }
	public V* Current { get { return mAt.mValues + mAt.mIndex; } }
	public void Remove() { mAt.Remove(); }
	public void Dispose() { }
}

// N7: `d.Keys` / `d.Values` (upstream's KeyEnumerator / ValueEnumerator):
// by-value cursors over the occupied slots; `foreach` takes them directly.
struct KeyEnumerator<K, V> : IEnumerator<K> {
	public K* mKeys;
	public int32* mHash;
	public int mUsed;
	public int mIndex;
	public Dictionary<K, V> mDict;

	public KeyEnumerator<K, V> GetEnumerator() { return this; }
	public bool MoveNext() {
		this.mIndex = this.mIndex + 1;
		while (this.mIndex < this.mUsed && this.mHash[this.mIndex] < 0) {
			this.mIndex = this.mIndex + 1;
		}
		return this.mIndex < this.mUsed;
	}
	public Result<K> GetNext() {
		if (this.MoveNext()) { return .Ok(this.Current); }
		return .Err;
	}
	public K Current { get { return this.mKeys[this.mIndex]; } }
	// N47: the loop goes on with the one after it.
	public void Remove() { this.mDict.RemoveSlot(this.mIndex); }
	public void Dispose() { }
}
struct ValueEnumerator<K, V> : IEnumerator<V> {
	public V* mValues;
	public int32* mHash;
	public int mUsed;
	public int mIndex;
	public Dictionary<K, V> mDict;

	public ValueEnumerator<K, V> GetEnumerator() { return this; }
	public ValueRefEnumerator<K, V> GetRefEnumerator() { return ValueRefEnumerator<K, V>(this); }
	public bool MoveNext() {
		this.mIndex = this.mIndex + 1;
		while (this.mIndex < this.mUsed && this.mHash[this.mIndex] < 0) {
			this.mIndex = this.mIndex + 1;
		}
		return this.mIndex < this.mUsed;
	}
	public Result<V> GetNext() {
		if (this.MoveNext()) { return .Ok(this.Current); }
		return .Err;
	}
	public V Current { get { return this.mValues[this.mIndex]; } }
	public void Remove() { this.mDict.RemoveSlot(this.mIndex); }
	public void Dispose() { }
}
