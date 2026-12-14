// NewBF corlib: the parts of Dictionary that few programs use. A program that
// names none of them is compiled without this file.
extension Dictionary<K, V> {
	public Result<V> GetValue(K key) {
		if (this.TryGetValue(key, let v)) { return .Ok(v); }
		return .Err;
	}
	public bool ContainsValue(V value) {
		for (int i = this.NextSlot(-1); this.HasSlot(i); i = this.NextSlot(i)) {
			if (this.mValues[i] == value) { return true; }
		}
		return false;
	}
	/// Takes the key out, and gives it and its value.
	public Result<(K key, V value)> GetAndRemove(K key) {
		for (int i = this.NextSlot(-1); this.HasSlot(i); i = this.NextSlot(i)) {
			if (this.mKeys[i] == key) {
				(K key, V value) pair = (this.mKeys[i], this.mValues[i]);
				this.RemoveSlot(i);
				return .Ok(pair);
			}
		}
		return .Err;
	}
	public bool TryGetRef(K key, out K* matchKey, out V* value) {
		for (int i = this.NextSlot(-1); this.HasSlot(i); i = this.NextSlot(i)) {
			if (this.mKeys[i] == key) { matchKey = this.mKeys + i; value = this.mValues + i; return true; }
		}
		matchKey = null;
		value = null;
		return false;
	}
	public bool TryGet(K key, out K matchKey, out V value) {
		for (int i = this.NextSlot(-1); this.HasSlot(i); i = this.NextSlot(i)) {
			if (this.mKeys[i] == key) { matchKey = this.mKeys[i]; value = this.mValues[i]; return true; }
		}
		matchKey = default;
		value = default;
		return false;
	}
}
