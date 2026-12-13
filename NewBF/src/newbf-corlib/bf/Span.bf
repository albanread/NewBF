// NewBF corlib — System.Span<T>: a pointer and a length over someone else's
// elements.
//
// Ported from upstream Beef corlib src/Span.bf.
// Copyright (c) 2019 BeefyTech LLC (MIT License; see beef-tests/UPSTREAM-LICENSE.txt).
//
// N24: NewBF had no Span: `Span<int32>` lowered to a bare pointer, so
// `params Span<T>` and `foreach` over a span could not work. Divergences:
//   - `foreach` over a Span is lowered by sema as a counting loop over
//     `mPtr`/`mLength` (it binds `ref` elements and `@x` in place); the
//     Enumerator below serves code that calls `GetEnumerator()` itself.
//   - No `IEnumerable<T>` base yet (NewBF's interface returns a heap
//     enumerator; a struct would need its result boxed), no OptSpan.
//   - A heap `T[]` in NewBF is a pointer to its first element with the count
//     just before it, so `(T*)(void*)array` and `array.Count` replace
//     upstream's `[Friend]GetRef(0)` / `mLength`.
struct Span<T>
{
	public typealias Enumerator = SpanEnumerator<T>;
	public typealias ReverseEnumerator = SpanReverseEnumerator<T>;
	protected T* mPtr;
	protected int mLength;

	public this()
	{
		mPtr = null;
		mLength = 0;
	}

	// Before the `T[]` overloads: both are a pointer in NewBF's IR, and the
	// first that matches wins.
	public this(T* memory, int length)
	{
		mPtr = memory;
		mLength = length;
	}

	public this(T[] array)
	{
		if (array == null)
		{
			mPtr = null;
			mLength = 0;
			return;
		}
		mPtr = (T*)(void*)array;
		mLength = array.Count;
	}

	public this(T[] array, int index)
	{
		mPtr = (T*)(void*)array + index;
		mLength = array.Count - index;
	}

	public this(T[] array, int index, int length)
	{
		if (length == 0)
			mPtr = null;
		else
			mPtr = (T*)(void*)array + index;
		mLength = length;
	}

	public static implicit operator Span<T> (T[] array)
	{
		return .(array);
	}

	public int Length
	{
		get { return mLength; }
		set mut { mLength = value; }
	}

	public T* Ptr
	{
		get { return mPtr; }
		set mut { mPtr = value; }
	}

	public T* EndPtr
	{
		get { return mPtr + mLength; }
	}

	public bool IsEmpty
	{
		get { return mLength == 0; }
	}

	public bool IsNull
	{
		get { return mPtr == null; }
	}

	public T this[int index]
	{
		get { return mPtr[index]; }
		set { mPtr[index] = value; }
	}

	// N37: the element's place (upstream's indexer returns `ref T`).
	public T* ref_this(int index) { return mPtr + index; }
	public T* ref_this(Index index) { return mPtr + index.Get(mLength); }

	// N36: `span[^1]`.
	public T this[Index index]
	{
		get { return mPtr[index.Get(mLength)]; }
		set { mPtr[index.Get(mLength)] = value; }
	}

	// N32: `span[1...]`, `span[...^2]`: a sub-span (upstream's checks left
	// out).
	public Span<T> this[IndexRange range]
	{
		get
		{
			int start = range.mStart.Get(mLength);
			int end = range.mEnd.Get(mLength);
			if (range.mIsClosed)
				end++;
			return .(mPtr + start, end - start);
		}
	}

	// N32: the elements last to first (upstream's nested ReverseEnumerator).
	public SpanReverseEnumerator<T> Reversed
	{
		get { return .(this); }
	}

	public Span<T> Slice(int index)
	{
		return .(mPtr + index, mLength - index);
	}

	public Span<T> Slice(int index, int length)
	{
		return .(mPtr + index, length);
	}

	public void Adjust(int ofs) mut
	{
		mPtr += ofs;
		mLength -= ofs;
	}

	public void Clear() mut
	{
		mLength = 0;
	}

	public int IndexOf(T item)
	{
		for (int i = 0; i < mLength; i++)
			if (mPtr[i] == item)
				return i;
		return -1;
	}

	public void RemoveFromStart(int length) mut
	{
		mPtr += length;
		mLength -= length;
	}

	public void RemoveFromEnd(int length) mut
	{
		mLength -= length;
	}

	public void RemoveToEnd(int startIdx) mut
	{
		mLength = startIdx;
	}

	public void CopyTo(T[] destination)
	{
		T* dst = (T*)(void*)destination;
		for (int i = 0; i < mLength; i++)
			dst[i] = mPtr[i];
	}

	public void CopyTo(Span<T> destination)
	{
		T* dst = destination.Ptr;
		for (int i = 0; i < mLength; i++)
			dst[i] = mPtr[i];
	}

	public void CopyTo(int index, Span<T> array, int arrayIndex, int count)
	{
		T* dst = array.Ptr;
		for (int i = 0; i < count; i++)
			dst[i + arrayIndex] = mPtr[i + index];
	}

	// N42: in place; two that are equal keep their order.
	public void Sort(delegate int(T a, T b) comp) {
		int n = this.mLength;
		if (n < 2) { return; }
		T* at = this.mPtr;
		T* to = (T*)Internal.Malloc(n * strideof(T));
		for (int width = 1; width < n; width *= 2) {
			for (int lo = 0; lo < n; lo += width * 2) {
				int mid = lo + width < n ? lo + width : n;
				int hi = mid + width < n ? mid + width : n;
				int a = lo;
				int b = mid;
				for (int k = lo; k < hi; k++) {
					if (a < mid && (b >= hi || comp(at[b], at[a]) >= 0)) { to[k] = at[a]; a++; }
					else { to[k] = at[b]; b++; }
				}
			}
			for (int k = 0; k < n; k++) { at[k] = to[k]; }
		}
		Internal.Free(to);
	}
	public void Reverse() {
		int i = 0;
		int j = this.mLength - 1;
		while (i < j) {
			T v = this.mPtr[i];
			this.mPtr[i] = this.mPtr[j];
			this.mPtr[j] = v;
			i++;
			j--;
		}
	}

	public Span<uint8> ToRawData()
	{
		return .((uint8*)(void*)mPtr, mLength * sizeof(T));
	}

	public SpanEnumerator<T> GetEnumerator()
	{
		return .(this);
	}
}

// Upstream's nested `Span<T>.Enumerator`, at top level as List's is.
struct SpanEnumerator<T> : IEnumerator<T>
{
	private Span<T> mList;
	private int mIndex;
	private T* mCurrent;

	public this(Span<T> list)
	{
		mList = list;
		mIndex = 0;
		mCurrent = null;
	}

	public void Dispose()
	{
	}

	public bool MoveNext() mut
	{
		if (mIndex < mList.Length)
		{
			T* p = mList.Ptr;
			mCurrent = p + mIndex;
			mIndex++;
			return true;
		}
		mCurrent = null;
		return false;
	}

	public T Current
	{
		get { return *mCurrent; }
	}

	public int Index
	{
		get { return mIndex - 1; }
	}

	public Result<T> GetNext() mut
	{
		if (!MoveNext())
			return .Err;
		return .Ok(*mCurrent);
	}
}

// N32: upstream's nested `Span<T>.ReverseEnumerator`, at top level.
struct SpanReverseEnumerator<T> : IEnumerator<T>
{
	private Span<T> mList;
	private int mIndex;
	private T* mCurrent;

	public this(Span<T> list)
	{
		mList = list;
		mIndex = list.Length;
		mCurrent = null;
	}

	public void Dispose()
	{
	}

	public bool MoveNext() mut
	{
		if (mIndex > 0)
		{
			mIndex--;
			T* p = mList.Ptr;
			mCurrent = p + mIndex;
			return true;
		}
		mCurrent = null;
		return false;
	}

	public T Current
	{
		get { return *mCurrent; }
	}

	public int Index
	{
		get { return mIndex; }
	}

	public Result<T> GetNext() mut
	{
		if (!MoveNext())
			return .Err;
		return .Ok(*mCurrent);
	}
}
