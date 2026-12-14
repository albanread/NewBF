// NewBF corlib — Dictionary<K, V>: a hash map with open addressing (N6).
//
// The API follows upstream Beef's System.Collections.Dictionary (BeefLibs,
// MIT, Copyright (c) 2019 BeefyTech LLC): Add / TryAdd / ContainsKey /
// TryGetValue / Remove / Clear / Count / the `this[key]` indexer, and
// `foreach` over the (key, value) pairs in insertion-slot order. The pair is
// upstream's named tuple `(K key, V value)` (N36; `KeyValuePair<K, V>` names
// the same type). The implementation is our own: linear
// probing over three parallel buffers (keys, values, slot states), growing at
// 3/4 load. Hashing (N7): `key.GetHashCode()` — the primitive structs', String's,
// a user type's own, or Object's default (the reference) — and `==` for
// equality, as upstream. `Keys` / `Values` are by-value enumerators.
class Dictionary<K, V> {
	// N36: upstream's nested name.
	public typealias Enumerator = DictionaryEnumerator<K, V>;

	K* mKeys;
	V* mValues;
	int32* mState;     // 0 = empty, 1 = full, 2 = removed (tombstone)
	int mCount;
	int mUsed;         // full + tombstones (the probe-length bound)
	int mCap;

	public this() {
		this.Alloc(8);
	}
	public ~this() {
		Internal.Free(this.mKeys);
		Internal.Free(this.mValues);
		Internal.Free(this.mState);
	}

	void Alloc(int cap) {
		this.mCap = cap;
		this.mKeys = Internal.Malloc(cap * strideof(K));
		this.mValues = Internal.Malloc(cap * strideof(V));
		this.mState = Internal.Malloc(cap * 4);
		for (int i = 0; i < cap; i++) {
			this.mState[i] = 0;
		}
		this.mCount = 0;
		this.mUsed = 0;
	}

	int Home(K key) {
		int h = key.GetHashCode();
		h = (h ^ (h >> 16)) % this.mCap;
		if (h < 0) { h = h + this.mCap; }
		return h;
	}

	// The slot holding `key`, or -1.
	int Find(K key) {
		int i = this.Home(key);
		for (int n = 0; n < this.mCap; n++) {
			int32 st = this.mState[i];
			if (st == 0) { return -1; }
			if (st == 1 && this.mKeys[i] == key) { return i; }
			i = i + 1;
			if (i == this.mCap) { i = 0; }
		}
		return -1;
	}

	void Grow() {
		K* oldKeys = this.mKeys;
		V* oldValues = this.mValues;
		int32* oldState = this.mState;
		int oldCap = this.mCap;
		this.Alloc(oldCap * 2);
		for (int i = 0; i < oldCap; i++) {
			if (oldState[i] == 1) { this.Insert(oldKeys[i], oldValues[i]); }
		}
		Internal.Free(oldKeys);
		Internal.Free(oldValues);
		Internal.Free(oldState);
	}

	// Insert a key known to be absent.
	void Insert(K key, V value) {
		if ((this.mUsed + 1) * 4 > this.mCap * 3) { this.Grow(); }
		int i = this.Home(key);
		while (this.mState[i] == 1) {
			i = i + 1;
			if (i == this.mCap) { i = 0; }
		}
		if (this.mState[i] == 0) { this.mUsed = this.mUsed + 1; }
		this.mState[i] = 1;
		this.mKeys[i] = key;
		this.mValues[i] = value;
		this.mCount = this.mCount + 1;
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
		bool isNew = this.Find(key) < 0;
		if (isNew) { this.Insert(key, default(V)); }
		int i = this.Find(key);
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
			e.mState = this.mState;
			e.mCap = this.mCap;
			e.mIndex = -1;
			return e;
		}
	}
	public ValueEnumerator<K, V> Values {
		get {
			ValueEnumerator<K, V> e = ?;
			e.mValues = this.mValues;
			e.mState = this.mState;
			e.mCap = this.mCap;
			e.mIndex = -1;
			return e;
		}
	}

	public DictionaryEnumerator<K, V> GetEnumerator() { return DictionaryEnumerator<K, V>(this); }
	// N38: what `for (var kv in ref dict)` goes through.
	public DictionaryRefEnumerator<K, V> GetRefEnumerator() { return DictionaryRefEnumerator<K, V>(this); }

	// The first full slot after `i`, or mCap.
	public int NextSlot(int i) {
		int k = i + 1;
		while (k < this.mCap && this.mState[k] != 1) { k = k + 1; }
		return k;
	}
	public bool HasSlot(int i) { return i < this.mCap; }
	public K SlotKey(int i) { return this.mKeys[i]; }
	public V* SlotValue(int i) { return this.mValues + i; }
	public void RemoveSlot(int i) {
		this.mState[i] = 2;
		this.mCount = this.mCount - 1;
	}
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
	public void Dispose() { }
}

// N7: `d.Keys` / `d.Values` (upstream's KeyEnumerator / ValueEnumerator):
// by-value cursors over the occupied slots; `foreach` takes them directly.
struct KeyEnumerator<K, V> : IEnumerator<K> {
	public K* mKeys;
	public int32* mState;
	public int mCap;
	public int mIndex;

	public KeyEnumerator<K, V> GetEnumerator() { return this; }
	public bool MoveNext() {
		this.mIndex = this.mIndex + 1;
		while (this.mIndex < this.mCap && this.mState[this.mIndex] != 1) {
			this.mIndex = this.mIndex + 1;
		}
		return this.mIndex < this.mCap;
	}
	public Result<K> GetNext() {
		if (this.MoveNext()) { return .Ok(this.Current); }
		return .Err;
	}
	public K Current { get { return this.mKeys[this.mIndex]; } }
	public void Dispose() { }
}
struct ValueEnumerator<K, V> : IEnumerator<V> {
	public V* mValues;
	public int32* mState;
	public int mCap;
	public int mIndex;

	public ValueEnumerator<K, V> GetEnumerator() { return this; }
	public ValueRefEnumerator<K, V> GetRefEnumerator() { return ValueRefEnumerator<K, V>(this); }
	public bool MoveNext() {
		this.mIndex = this.mIndex + 1;
		while (this.mIndex < this.mCap && this.mState[this.mIndex] != 1) {
			this.mIndex = this.mIndex + 1;
		}
		return this.mIndex < this.mCap;
	}
	public Result<V> GetNext() {
		if (this.MoveNext()) { return .Ok(this.Current); }
		return .Err;
	}
	public V Current { get { return this.mValues[this.mIndex]; } }
	public void Dispose() { }
}
