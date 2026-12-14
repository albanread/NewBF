// NewBF corlib — Queue<T> (N40), by upstream Beef's API (System.Collections
// .Queue, BeefLibs, MIT, Copyright (c) 2019 BeefyTech LLC). The code is our
// own: a ring of `mCap` slots, the first item at `mHead`.
class Queue<T> {
	public typealias Enumerator = QueueEnumerator<T>;
	T* mItems;
	int mCap;
	int mHead;
	int mCount;

	public this() { Alloc(8); }
	public this(int capacity) { Alloc(capacity < 1 ? 1 : capacity); }
	public ~this() { Internal.Free(mItems); }

	void Alloc(int cap) {
		mCap = cap;
		mItems = Internal.Malloc(cap * strideof(T));
	}

	void Grow() {
		T* old = mItems;
		int oldCap = mCap;
		Alloc(oldCap * 2);
		for (int i = 0; i < mCount; i++) { mItems[i] = old[(mHead + i) % oldCap]; }
		mHead = 0;
		Internal.Free(old);
	}

	T* At(int i) { return &mItems[(mHead + i) % mCap]; }

	public int Count { get { return mCount; } }
	public bool IsEmpty { get { return mCount == 0; } }

	public T this[int index] {
		get { Runtime.Assert((uint)index < (uint)mCount, "Queue index out of range"); return *At(index); }
		set { Runtime.Assert((uint)index < (uint)mCount, "Queue index out of range"); *At(index) = value; }
	}

	public ref T Front { get { Runtime.Assert(mCount != 0, "The queue is empty"); return ref *At(0); } }
	public ref T Back { get { Runtime.Assert(mCount != 0, "The queue is empty"); return ref *At(mCount - 1); } }
	public void CopyTo(Span<T> span) { for (int i = 0; i < mCount; i++) { span.mPtr[i] = *At(i); } }

	public void Enqueue(T item) { Add(item); }
	public void Add(T item) {
		if (mCount == mCap) { Grow(); }
		*At(mCount) = item;
		mCount = mCount + 1;
	}
	public void AddFront(T item) {
		if (mCount == mCap) { Grow(); }
		mHead = (mHead + mCap - 1) % mCap;
		mItems[mHead] = item;
		mCount = mCount + 1;
	}

	public T Dequeue() {
		Runtime.Assert(mCount > 0, "The queue is empty");
		T v = *At(0);
		mHead = (mHead + 1) % mCap;
		mCount = mCount - 1;
		return v;
	}
	public T PopFront() { return Dequeue(); }
	public Result<T> TryPopFront() {
		if (mCount == 0) { return .Err; }
		return .Ok(Dequeue());
	}
	public T PopBack() {
		Runtime.Assert(mCount > 0, "The queue is empty");
		mCount = mCount - 1;
		return *At(mCount);
	}
	public Result<T> TryPopBack() {
		if (mCount == 0) { return .Err; }
		mCount = mCount - 1;
		return .Ok(*At(mCount));
	}
	public T Peek() {
		Runtime.Assert(mCount > 0, "The queue is empty");
		return *At(0);
	}
	public Result<T> TryPeek() {
		if (mCount == 0) { return .Err; }
		return .Ok(*At(0));
	}

	public bool Contains(T item) {
		for (int i = 0; i < mCount; i++) { if (*At(i) == item) { return true; } }
		return false;
	}
	public void RemoveAt(int index) {
		Runtime.Assert((uint)index < (uint)mCount, "Queue index out of range");
		for (int i = index; i < mCount - 1; i++) { *At(i) = *At(i + 1); }
		mCount = mCount - 1;
	}
	public void Clear() { mCount = 0; mHead = 0; }

	public QueueEnumerator<T> GetEnumerator() { return QueueEnumerator<T>(this); }
}

struct QueueEnumerator<T> : IEnumerator<T> {
	Queue<T> mQueue;
	int mIndex;

	public this(Queue<T> q) { mQueue = q; mIndex = -1; }
	public bool MoveNext() mut { mIndex = mIndex + 1; return mIndex < mQueue.Count; }
	public Result<T> GetNext() mut {
		if (this.MoveNext()) { return .Ok(this.Current); }
		return .Err;
	}
	public T Current { get { return mQueue[mIndex]; } }
	public int Index { get { return mIndex; } }
	public int Count { get { return mQueue.Count; } }
	public void Remove() mut { mQueue.RemoveAt(mIndex); mIndex = mIndex - 1; }
	public void Dispose() { }
}

extension Queue<T> where T : delete {
	// N47: its items are deleted, and it is empty.
	public void ClearAndDeleteItems() {
		for (var item in this) { delete item; }
		this.Clear();
	}
}
