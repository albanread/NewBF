// NewBF corlib: the parts of List and Span that few programs use. A program
// that names none of them is compiled without this file.
extension List<T> {
	public int Capacity {
		get { return this.mCap; }
		set { this.Reserve(value); }
	}
	public T* EnsureCapacity(int min, bool autoFree) { this.Reserve(min); return this.mItems; }
	public void AddFront(T item) { this.Insert(0, item); }
	public int FindIndex(delegate bool(T item) match) {
		for (int i = 0; i < this.mCount; i++) {
			if (match(this.mItems[i])) { return i; }
		}
		return -1;
	}
	public SpanReverseEnumerator<T> Reversed { get { Span<T> s = Span<T>(this.mItems, this.mCount); return SpanReverseEnumerator<T>(s); } }
	public int LastIndexOf(T item) {
		for (int i = this.mCount - 1; i >= 0; i--) {
			if (this.mItems[i] == item) { return i; }
		}
		return -1;
	}
	/// The items that `match` are taken out; how many there were.
	public int RemoveAll(delegate bool(T item) match) {
		int kept = 0;
		for (int i = 0; i < this.mCount; i++) {
			T item = this.mItems[i];
			if (!match(item)) { this.mItems[kept] = item; kept++; }
		}
		int gone = this.mCount - kept;
		this.mCount = kept;
		return gone;
	}
	public Result<T> GetAndRemove(T item) {
		for (int i = 0; i < this.mCount; i++) {
			if (this.mItems[i] == item) {
				T was = this.mItems[i];
				this.RemoveAt(i);
				return .Ok(was);
			}
		}
		return .Err;
	}
	public Span<T> GetRange(int offset) { return Span<T>(this.mItems + offset, this.mCount - offset); }
	public Span<T> GetRange(int offset, int count) {
		Runtime.Assert(offset >= 0 && count >= 0 && offset + count <= this.mCount, "List: the range is not in it");
		return Span<T>(this.mItems + offset, count);
	}
	public void Resize(int size) { this.Resize(size, default); }
	public void Resize(int size, T fill) {
		this.Reserve(size);
		for (int i = this.mCount; i < size; i++) { this.mItems[i] = fill; }
		this.mCount = size;
	}
	public void CopyTo(T[] array) { this.CopyTo(0, array, 0, this.mCount); }
	public void CopyTo(T[] array, int arrayIndex) { this.CopyTo(0, array, arrayIndex, this.mCount); }
	public void CopyTo(int index, T[] array, int arrayIndex, int count) {
		Runtime.Assert(index >= 0 && index + count <= this.mCount && arrayIndex >= 0 && arrayIndex + count <= array.Count, "List.CopyTo: no room");
		for (int i = 0; i < count; i++) { array[arrayIndex + i] = this.mItems[index + i]; }
	}
	public void CopyTo(Span<T> to) { this.CopyTo(0, to, 0, this.mCount); }
	public void CopyTo(Span<T> to, int at) { this.CopyTo(0, to, at, this.mCount); }
	public void CopyTo(int index, Span<T> to, int at, int count) {
		Runtime.Assert(index >= 0 && count >= 0 && index + count <= this.mCount && at >= 0 && at + count <= to.Length, "CopyTo: no room");
		for (int i = 0; i < count; i++) { to.Ptr[at + i] = this.mItems[index + i]; }
	}
	public int IndexOf(T item, int index, int count) {
		for (int i = index; i < index + count; i++) { if (this.mItems[i] == item) { return i; } }
		return -1;
	}
	public void CopyTo(List<T> other) {
		for (int i = 0; i < this.mCount; i++) { other.Add(this.mItems[i]); }
	}
	/// Room for `addSize` more items, which the list counts at once: where
	/// the first of them is. (`GrowUnitialized` is upstream's older name.)
	public T* GrowUninitialized(int addSize) {
		this.Reserve(this.mCount + addSize);
		this.mCount += addSize;
		return this.mItems + (this.mCount - addSize);
	}
	public T* GrowUnitialized(int addSize) { return this.GrowUninitialized(addSize); }
	public void Insert(int index, Span<T> items) {
		Runtime.Assert((uint)index <= (uint)this.mCount, "List.Insert: no such index");
		this.Reserve(this.mCount + items.Length);
		for (int i = this.mCount - 1; i >= index; i--) { this.mItems[i + items.Length] = this.mItems[i]; }
		for (int i = 0; i < items.Length; i++) { this.mItems[index + i] = items.Ptr[i]; }
		this.mCount += items.Length;
	}
	/// The last items take the place of those taken out.
	public void RemoveRangeFast(int index, int count) {
		Runtime.Assert(index >= 0 && count >= 0 && index + count <= this.mCount, "List: the range removed is not in it");
		int after = this.mCount - (index + count);
		int moved = count < after ? count : after;
		for (int i = 0; i < moved; i++) { this.mItems[index + i] = this.mItems[this.mCount - moved + i]; }
		this.mCount -= count;
	}
	public void Set(Span<T> span) {
		this.mCount = 0;
		this.Insert(0, span);
	}
	public void SetAll(T value) {
		for (int i = 0; i < this.mCount; i++) { this.mItems[i] = value; }
	}
	/// The place of `item` in a list in order; where it is not there, `~` of
	/// the place it would have.
	public int BinarySearch(T item, delegate int(T a, T b) compare) {
		int lo = 0;
		int hi = this.mCount - 1;
		while (lo <= hi) {
			int mid = (lo + hi) / 2;
			int c = compare(this.mItems[mid], item);
			if (c == 0) { return mid; }
			if (c < 0) { lo = mid + 1; } else { hi = mid - 1; }
		}
		return ~lo;
	}
	public int BinarySearchAlt<TAlt>(TAlt item, delegate int(T a, TAlt b) compare) {
		int lo = 0;
		int hi = this.mCount - 1;
		while (lo <= hi) {
			int mid = (lo + hi) / 2;
			int c = compare(this.mItems[mid], item);
			if (c == 0) { return mid; }
			if (c < 0) { lo = mid + 1; } else { hi = mid - 1; }
		}
		return ~lo;
	}
	public int BinarySearch(T item) {
		int lo = 0;
		int hi = this.mCount - 1;
		while (lo <= hi) {
			int mid = (lo + hi) / 2;
			if (this.mItems[mid] == item) { return mid; }
			if (this.mItems[mid] < item) { lo = mid + 1; } else { hi = mid - 1; }
		}
		return ~lo;
	}
}

extension List<T> where T : delete {
	public void ClearAndDeleteItems() {
		for (int i = 0; i < this.mCount; i++) { delete this.mItems[i]; }
		this.mCount = 0;
	}
}

extension List<T> {
	// N47: what `for (var x in ref list)` goes through where `@x` is taken out.
	public ListRefEnumerator<T> GetRefEnumerator() { return ListRefEnumerator<T>(this); }
}

struct ListRefEnumerator<T> {
	ListEnumerator<T> mAt;
	List<T> mList;

	public this(List<T> list) { mAt = ListEnumerator<T>(list); mList = list; }
	public bool MoveNext() mut { return mAt.MoveNext(); }
	public T* Current { get { return mList.Ptr + mAt.Index; } }
	public int Index { get { return mAt.Index; } }
	public int Count { get { return mList.Count; } }
	public void Remove() mut { mAt.Remove(); }
	public void RemoveFast() mut {
		T* last = mList.Ptr + (mList.Count - 1);
		mList.Ptr[mAt.Index] = *last;
		mList.RemoveAt(mList.Count - 1);
		mAt.mIndex--;
	}
	public void Dispose() { }
}
