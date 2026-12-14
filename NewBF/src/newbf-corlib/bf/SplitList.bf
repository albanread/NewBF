// NewBF corlib — SplitList<T> (N43), by upstream Beef's API (System.Collections
// .SplitList, BeefLibs, MIT, Copyright (c) 2019 BeefyTech LLC). The code is our
// own: a list whose items lie field by field, each field in a column. A column
// begins at the field's place in T times `mStep`, so nothing about T is kept.
// `l[i].mA` and `l.Data.mA` are written as `At` and `Column` by the checks.
class SplitColumns {
	public static Span<F> Of<F>(Span<uint8> column) => Span<F>((F*)column.Ptr, column.Length);

	[Comptime]
	public static String Each<T>(StringView text) {
		String code = new String();
		for (let f in typeof(T).GetFields()) {
			if (f.IsStatic) { continue; }
			String t = scope String();
			f.FieldType.ToString(t);
			code.AppendF(text, t, f.Name);
		}
		return code;
	}

	public static void Set<T>(uint8* items, int step, int i, T item) {
		Compiler.Mixin(SplitColumns.Each<T>("(({0}*)(items + offsetof(T, {1}) * step))[i] = item.[Friend]{1};\n"));
	}

	public static T Get<T>(uint8* items, int step, int i) {
		T item = default;
		Compiler.Mixin(SplitColumns.Each<T>("item.[Friend]{1} = (({0}*)(items + offsetof(T, {1}) * step))[i];\n"));
		return item;
	}

	public static void Move<T>(uint8* to, int toStep, int at, uint8* from, int fromStep, int first, int n) {
		Compiler.Mixin(SplitColumns.Each<T>("Internal.MemMove(to + offsetof(T, {1}) * toStep + at * strideof({0}), from + offsetof(T, {1}) * fromStep + first * strideof({0}), n * strideof({0}));\n"));
	}

	// How often a field's stride is more than its size: the next field of T
	// may lie in the room at the end of the one before.
	public static int Room<T>() {
		int most = 1;
		Compiler.Mixin(SplitColumns.Each<T>("if (sizeof({0}) > 0) most = Math.Max(most, (strideof({0}) + sizeof({0}) - 1) / sizeof({0}));\n"));
		return most;
	}
}

public struct SplitListEntry<T> {
	SplitList<T> mList;
	int mIdx;

	public this(SplitList<T> list, int idx) { mList = list; mIdx = idx; }

	public T Value {
		get => SplitColumns.Get<T>(mList.mItems, mList.mStep, mIdx);
		set { SplitColumns.Set<T>(mList.mItems, mList.mStep, mIdx, value); }
	}

	public static implicit operator T(SplitListEntry<T> e) => e.Value;

	public uint8* __At(int offset, int stride) => mList.mItems + offset * mList.mStep + mIdx * stride;
}

public struct SplitListColumns<T> {
	SplitList<T> mList;

	public this(SplitList<T> list) { mList = list; }

	public Span<uint8> __Column(int offset) => Span<uint8>(mList.mItems + offset * mList.mStep, mList.mSize);
}

public struct SplitListEnumerator<T> : IEnumerator<SplitListEntry<T>> {
	SplitList<T> mList;
	int mIndex;

	public this(SplitList<T> list) { mList = list; mIndex = -1; }

	public int Index => mIndex;
	public int Count => mList.mSize;
	public SplitListEntry<T> Current => SplitListEntry<T>(mList, mIndex);

	public bool MoveNext() mut {
		if (mIndex + 1 >= mList.mSize) { return false; }
		mIndex++;
		return true;
	}
	public Result<SplitListEntry<T>> GetNext() mut {
		if (mIndex + 1 >= mList.mSize) { return .Err; }
		mIndex++;
		return SplitListEntry<T>(mList, mIndex);
	}
	public void Remove() mut {
		mList.RemoveAt(mIndex);
		mIndex--;
	}
	public void RemoveFast() mut {
		mList.TakeFast(mIndex);
		mIndex--;
	}
	public void Reset() mut { mIndex = -1; }
}

class SplitList<T> : IEnumerable<SplitListEntry<T>> where T : struct {
	uint8* mItems;
	int mSize;
	int mCap;
	int mStep;

	public typealias Entry = SplitListEntry<T>;
	public typealias Columns = SplitListColumns<T>;
	public typealias Enumerator = SplitListEnumerator<T>;

	public ~this() { Internal.Free(mItems); }

	public int Count => mSize;
	public int AllocSize => mCap;
	public bool IsEmpty => mSize == 0;
	public SplitListColumns<T> Data => SplitListColumns<T>(this);

	public SplitListEntry<T> this[int index] {
		get {
			Runtime.Assert(index >= 0 && index < mSize);
			return SplitListEntry<T>(this, index);
		}
	}

	public void Reserve(int size) {
		if (size <= mCap) { return; }
		int step = size * SplitColumns.Room<T>();
		uint8* items = Internal.Malloc(step * strideof(T) + 1);
		if (mSize > 0) { SplitColumns.Move<T>(items, step, 0, mItems, mStep, 0, mSize); }
		Internal.Free(mItems);
		mItems = items;
		mCap = size;
		mStep = step;
	}

	// (`item` is a copy: it may be one of the list's own.)
	public void Add(T item) {
		if (mSize == mCap) { Reserve(mCap == 0 ? 4 : mCap * 2); }
		SplitColumns.Set<T>(mItems, mStep, mSize, item);
		mSize++;
	}

	public void Clear() { mSize = 0; }

	public void RemoveAt(int index) { Take(index, 1); }

	public void RemoveRange(int index, int count) {
		Take(index, count);
	}

	void Take(int index, int count) {
		Runtime.Assert(index >= 0 && count >= 0 && index + count <= mSize);
		int rest = mSize - index - count;
		if (rest > 0 && count > 0) { SplitColumns.Move<T>(mItems, mStep, index, mItems, mStep, index + count, rest); }
		mSize -= count;
	}

	/// Will change the order of items in the list
	public void RemoveAtFast(int index) {
		TakeFast(index);
	}

	public void TakeFast(int index) {
		Runtime.Assert(index >= 0 && index < mSize);
		if (index < mSize - 1) { SplitColumns.Move<T>(mItems, mStep, index, mItems, mStep, mSize - 1, 1); }
		mSize--;
	}

	public bool Remove(T item) {
		int i = IndexOf(item);
		if (i < 0) { return false; }
		RemoveAt(i);
		return true;
	}

	public bool Contains(T item) => IndexOf(item) >= 0;

	public int IndexOf(T item) => IndexOf(item, 0, mSize);
	public int IndexOf(T item, int index) => IndexOf(item, index, mSize - index);
	public int IndexOf(T item, int index, int count) {
		for (int i = index; i < index + count; i++) {
			if (SplitColumns.Get<T>(mItems, mStep, i) == item) { return i; }
		}
		return -1;
	}
	public int LastIndexOf(T item) {
		for (int i = mSize - 1; i >= 0; i--) {
			if (SplitColumns.Get<T>(mItems, mStep, i) == item) { return i; }
		}
		return -1;
	}

	public int FindIndex(Predicate<T> match) {
		for (int i = 0; i < mSize; i++) {
			if (match(SplitColumns.Get<T>(mItems, mStep, i))) { return i; }
		}
		return -1;
	}

	public void CopyTo(Span<T> span) {
		for (int i = 0; i < span.Length; i++) { span[i] = this[i].Value; }
	}

	public SplitListEnumerator<T> GetEnumerator() => SplitListEnumerator<T>(this);
}
