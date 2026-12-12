// NewBF corlib: Dictionary's methods that look a key up by a value of another
// type that has the same hash and compares with it (a `StringView` for a
// `String`). The names follow upstream Beef's System.Collections.Dictionary
// (BeefLibs, MIT, Copyright (c) 2019 BeefyTech LLC). A program that names none
// of them is compiled without this file.
extension Dictionary<K, V> {
	int FindAlt<A>(A key) {
		int h = key.GetHashCode();
		h = (h ^ (h >> 16)) % this.mCap;
		if (h < 0) { h = h + this.mCap; }
		int i = h;
		for (int n = 0; n < this.mCap; n++) {
			int32 st = this.mState[i];
			if (st == 0) { return -1; }
			if (st == 1 && this.mKeys[i] == key) { return i; }
			i = i + 1;
			if (i == this.mCap) { i = 0; }
		}
		return -1;
	}
	public bool ContainsKeyAlt<A>(A key) { return this.FindAlt<A>(key) >= 0; }
	public bool TryGetValueAlt<A>(A key, out V value) {
		int i = this.FindAlt<A>(key);
		if (i < 0) { value = default(V); return false; }
		value = this.mValues[i];
		return true;
	}
	public Result<V> GetValueAlt<A>(A key) {
		int i = this.FindAlt<A>(key);
		if (i < 0) { return .Err; }
		return .Ok(this.mValues[i]);
	}
	public bool TryGetAlt<A>(A key, out K matchKey, out V value) {
		int i = this.FindAlt<A>(key);
		if (i < 0) { matchKey = default(K); value = default(V); return false; }
		matchKey = this.mKeys[i];
		value = this.mValues[i];
		return true;
	}
	public bool TryGetRefAlt<A>(A key, out K* matchKey, out V* value) {
		int i = this.FindAlt<A>(key);
		if (i < 0) { matchKey = null; value = null; return false; }
		matchKey = this.mKeys + i;
		value = this.mValues + i;
		return true;
	}
	public bool RemoveAlt<A>(A key) {
		int i = this.FindAlt<A>(key);
		if (i < 0) { return false; }
		this.RemoveSlot(i);
		return true;
	}
	public Result<(K key, V value)> GetAndRemoveAlt<A>(A key) {
		int i = this.FindAlt<A>(key);
		if (i < 0) { return .Err; }
		(K key, V value) pair = (this.mKeys[i], this.mValues[i]);
		this.RemoveSlot(i);
		return .Ok(pair);
	}
	// True when no key equals `key`: the key's place and the value's are then
	// the caller's to fill in, the key with an equal one.
	public bool TryAddAlt<A>(A key, out K* keyPtr, out V* valuePtr) {
		int i = this.FindAlt<A>(key);
		bool isNew = i < 0;
		if (isNew) {
			if ((this.mUsed + 1) * 4 > this.mCap * 3) { this.Grow(); }
			int h = key.GetHashCode();
			h = (h ^ (h >> 16)) % this.mCap;
			if (h < 0) { h = h + this.mCap; }
			i = h;
			while (this.mState[i] == 1) {
				i = i + 1;
				if (i == this.mCap) { i = 0; }
			}
			if (this.mState[i] == 0) { this.mUsed = this.mUsed + 1; }
			this.mState[i] = 1;
			this.mKeys[i] = default(K);
			this.mValues[i] = default(V);
			this.mCount = this.mCount + 1;
		}
		keyPtr = this.mKeys + i;
		valuePtr = this.mValues + i;
		return isNew;
	}
}
