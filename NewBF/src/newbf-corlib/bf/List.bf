// NewBF corlib — List<T>: a growable generic array over Internal.
//
// Monomorphized per element type; the buffer is a raw T* indexed with T's
// stride, so List<int32> steps by 4 bytes and List<int> by 8 — the element
// type flows from the monomorph env into the typed-pointer machinery. v1
// sizes each slot by strideof(T) (N7: a value struct wider than 8 bytes
// overran the old fixed 8-byte slots); growth copies element-by-element through the typed pointer, so no
// byte-level memcpy (and no sizeof) is needed for the copy.
// N3: `List<T> : IEnumerable<T>` (the upstream relationship). Its own
// `GetEnumerator()` stays the by-value `ListEnumerator<T>` (and `foreach` over a
// List still takes the Count/Get fast path); the INTERFACE method is an explicit
// implementation returning a heap `ListIterator<T>`, reached only through an
// `IEnumerable<T>`-typed value — the consumer owns (deletes) it.
class List<T> : IEnumerable<T> {
	// N38: upstream's nested name.
	public typealias Enumerator = ListEnumerator<T>;

	T* mItems;
	int mCount;
	int mCap;

	public this() {
		this.mCap = 4;
		this.mItems = Internal.Malloc(this.mCap * strideof(T));
		this.mCount = 0;
	}
	// N21: upstream's `List(int capacity)`: room for `capacity` items up front.
	public this(int capacity) {
		this.mCap = capacity < 1 ? 1 : capacity;
		this.mItems = Internal.Malloc(this.mCap * strideof(T));
		this.mCount = 0;
	}
	// N40: upstream's: the items of an array or a span.
	public this(Span<T> span) {
		this.mCap = span.Length < 1 ? 1 : span.Length;
		this.mItems = Internal.Malloc(this.mCap * strideof(T));
		this.mCount = span.Length;
		for (int i = 0; i < span.Length; i++) { this.mItems[i] = span.Ptr[i]; }
	}
	public ~this() { Internal.Free(this.mItems); }

	public int Count() { return this.mCount; }
	// N7: upstream's `Count` is a property; NewBF keeps the method beside it.
	// N47: what is new is zero.
	public int Count
	{
		get { return this.mCount; }
		set
		{
			if (value > this.mCount)
			{
				this.Reserve(value);
				Internal.MemSet(this.mItems + this.mCount, 0, (value - this.mCount) * strideof(T));
			}
			this.mCount = value;
		}
	}
	/// N25: the backing store (upstream's `Ptr`).
	public T* Ptr { get { return this.mItems; } }
	/// N25: a list converts to a span over its items (upstream's operator).
	public static implicit operator Span<T>(List<T> list) { return Span<T>(list.mItems, list.mCount); }
	public T Get(int i) { return this.mItems[i]; }
	/// N35: upstream's `Front` / `Back` (there a `ref T`). N38: `ref_Back` is
	/// the place `ref l.Back` and `l.Back.mX = v` use.
	public T* ref_Front() { Runtime.Assert(this.mCount != 0); return this.mItems; }
	public T* ref_Back() { Runtime.Assert(this.mCount != 0); return this.mItems + (this.mCount - 1); }
	public T Front
	{
		get { Runtime.Assert(this.mCount != 0); return this.mItems[0]; }
		set { Runtime.Assert(this.mCount != 0); this.mItems[0] = value; }
	}
	public T Back
	{
		get { Runtime.Assert(this.mCount != 0); return this.mItems[this.mCount - 1]; }
		set { Runtime.Assert(this.mCount != 0); this.mItems[this.mCount - 1] = value; }
	}

	// A by-value cursor over this list's buffer: GetEnumerator copies the buffer
	// pointer + count into a `ListEnumerator<T>` value (declared top-level below,
	// NOT nested — `index_generic_decls` is member-blind, lower.rs:655-692, so a
	// nested generic enumerator would never monomorphize). Returned by value, so
	// the caller copies it into its own slot; no heap allocation. This is the
	// enumerator `foreach` (IT-T1) will drive; today it's exercised manually by
	// `enum_manual.bf` to prove the generic-value-struct ABI in isolation (R7).
	public ListEnumerator<T> GetEnumerator() {
		return ListEnumerator<T>(this);
	}

	// IEnumerable<T>: a heap cursor over this list (caller owns it).
	IEnumerator<T> IEnumerable<T>.GetEnumerator() {
		return new ListIterator<T>(this.mItems, this.mCount);
	}

	// A fresh heap `T[]` holding a copy of the elements (length = Count). The
	// caller owns it. `new T[n]` sizes by `T`'s stride via the monomorph env, so
	// the array is packed at the element width (4 bytes for `List<int32>`).
	public T[] ToArray() {
		T[] a = new T[this.mCount];
		for (int i = 0; i < this.mCount; i++) {
			a[i] = this.mItems[i];
		}
		return a;
	}

	// Indexer: `xs[i]` reads/writes the element in place (same as Get/Set, the
	// idiomatic form). Assumes a valid index (caller-checked).
	public T this[int i] {
		get { return this.mItems[i]; }
		set { this.mItems[i] = value; }
	}
	// N37: the element's place (upstream's indexer returns `ref T`).
	public T* ref_this(int i) { return this.mItems + i; }
	public T* ref_this(Index index) { return this.mItems + index.Get(this.mCount); }
	// N36: `list[^1]`.
	public T this[Index index] {
		get { return this.mItems[index.Get(this.mCount)]; }
		set { this.mItems[index.Get(this.mCount)] = value; }
	}
	// N32: `list[1...]`, `list[...^2]`: a span over part of the items.
	public Span<T> this[IndexRange range] {
		get { return Span<T>(this.mItems, this.mCount)[range]; }
	}

	public void Add(T v) {
		if (this.mCount >= this.mCap) { this.Grow(); }
		this.mItems[this.mCount] = v;
		this.mCount = this.mCount + 1;
	}

	// Append every element of `other` (in order). Reads through `other`'s public
	// surface, so it works for any same-typed list.
	// N33: any sequence of T (a list, a fixed-size array, a span, …).
	public void AddRange(Span<T> items) {
		// (N42: they may be this list's own: the old block goes last.)
		let count = items.Length;
		let old = this.mItems;
		if (this.mCount + count > this.mCap) {
			while (this.mCount + count > this.mCap) { this.mCap = this.mCap * 2; }
			this.mItems = Internal.Malloc(this.mCap * strideof(T));
			for (int i = 0; i < this.mCount; i++) { this.mItems[i] = old[i]; }
		}
		for (int i = 0; i < count; i++) { this.mItems[this.mCount + i] = items.Ptr[i]; }
		this.mCount = this.mCount + count;
		if (old != this.mItems) { Internal.Free(old); }
	}
	public void AddRange<TEnum>(TEnum items) where TEnum : IEnumerable<T> {
		for (let item in items.GetEnumerator()) {
			this.Add(item);
		}
	}
	// First / last element. Assume non-empty (caller-checked).
	public T First() { return this.mItems[0]; }
	public T Last() { return this.mItems[this.mCount - 1]; }

	// Remove the element at `index`, shifting later elements down one slot and
	// decrementing the count. Assumes a valid index (caller-checked).
	public void RemoveAt(int index) {
		Runtime.Assert((uint)index < (uint)this.mCount, "List.RemoveAt: no such index");
		for (int i = index; i < this.mCount - 1; i++) {
			this.mItems[i] = this.mItems[i + 1];
		}
		this.mCount = this.mCount - 1;
	}
	// Drop all elements (count to 0) while keeping the buffer for reuse.
	// N38: take the last or the first element out, and give it.
	public T PopBack() {
		Runtime.Assert(this.mCount != 0, "List: taken from an empty list");
		T v = this.mItems[this.mCount - 1];
		this.mCount = this.mCount - 1;
		return v;
	}
	public T PopFront() {
		Runtime.Assert(this.mCount != 0, "List: taken from an empty list");
		T v = this.mItems[0];
		this.RemoveAt(0);
		return v;
	}
	// Remove the first element equal to `value`; whether there was one.
	public bool Remove(T value) {
		for (int i = 0; i < this.mCount; i++) {
			if (this.mItems[i] == value) { this.RemoveAt(i); return true; }
		}
		return false;
	}
	public void RemoveRange(int index, int count) {
		Runtime.Assert(index >= 0 && count >= 0 && index + count <= this.mCount, "List: the range removed is not in it");
		for (int i = index; i + count < this.mCount; i++) { this.mItems[i] = this.mItems[i + count]; }
		this.mCount = this.mCount - count;
	}
	public void RemoveAtFast(int index) {
		Runtime.Assert((uint)index < (uint)this.mCount, "List.RemoveAt: no such index");
		this.mCount = this.mCount - 1;
		this.mItems[index] = this.mItems[this.mCount];
	}
	public bool IsEmpty { get { return this.mCount == 0; } }

	public void Reserve(int n) { while (this.mCap < n) { this.Grow(); } }

	public void Clear() {
		this.mCount = 0;
	}

	// Index of the first element equal to `value` (by ==), or -1 if absent.
	public int IndexOf(T value) {
		for (int32 i = 0; i < this.mCount; i++) {
			if (this.mItems[i] == value) { return i; }
		}
		return -1;
	}
	public int IndexOf(T value, int index) {
		for (int i = index; i < this.mCount; i++) {
			if (this.mItems[i] == value) { return i; }
		}
		return -1;
	}
	// Whether `value` occurs anywhere in the list.
	public bool Contains(T value) {
		return this.IndexOf(value) >= 0;
	}

	// Insert `value` at `index`, shifting elements [index..] up one slot.
	// Assumes 0 <= index <= count (caller-checked).
	public void Insert(int index, T value) {
		Runtime.Assert((uint)index <= (uint)this.mCount, "List.Insert: no such index");
		if (this.mCount >= this.mCap) { this.Grow(); }
		for (int i = this.mCount; i > index; i--) {
			this.mItems[i] = this.mItems[i - 1];
		}
		this.mItems[index] = value;
		this.mCount = this.mCount + 1;
	}
	// Reverse the elements in place.
	public void Reverse() {
		int i = 0;
		int j = this.mCount - 1;
		while (i < j) {
			T tmp = this.mItems[i];
			this.mItems[i] = this.mItems[j];
			this.mItems[j] = tmp;
			i = i + 1;
			j = j - 1;
		}
	}

	// Ascending, by `<` of the element type, or by a comparison that gives less
	// than 0, 0 or more (`l.Sort(scope (a, b) => b <=> a)`). Two that are equal
	// keep their order.
	public void Sort() {
		if (this.mCount < 2) { return; }
		T* from = this.mItems;
		T* to = (T*)Internal.Malloc(this.mCap * strideof(T));
		for (int width = 1; width < this.mCount; width *= 2) {
			for (int lo = 0; lo < this.mCount; lo += width * 2) {
				int mid = lo + width < this.mCount ? lo + width : this.mCount;
				int hi = mid + width < this.mCount ? mid + width : this.mCount;
				int a = lo;
				int b = mid;
				for (int k = lo; k < hi; k++) {
					if (a < mid && (b >= hi || !(from[b] < from[a]))) { to[k] = from[a]; a++; }
					else { to[k] = from[b]; b++; }
				}
			}
			T* was = from; from = to; to = was;
		}
		this.mItems = from;
		Internal.Free(to);
	}
	public void Sort(delegate int(T a, T b) comp) {
		if (this.mCount < 2) { return; }
		T* from = this.mItems;
		T* to = (T*)Internal.Malloc(this.mCap * strideof(T));
		for (int width = 1; width < this.mCount; width *= 2) {
			for (int lo = 0; lo < this.mCount; lo += width * 2) {
				int mid = lo + width < this.mCount ? lo + width : this.mCount;
				int hi = mid + width < this.mCount ? mid + width : this.mCount;
				int a = lo;
				int b = mid;
				for (int k = lo; k < hi; k++) {
					if (a < mid && (b >= hi || comp(from[b], from[a]) >= 0)) { to[k] = from[a]; a++; }
					else { to[k] = from[b]; b++; }
				}
			}
			T* was = from; from = to; to = was;
		}
		this.mItems = from;
		Internal.Free(to);
	}

	void Grow() {
		int nc = this.mCap * 2;
		T* nb = Internal.Malloc(nc * strideof(T));
		for (int i = 0; i < this.mCount; i++) {
			nb[i] = this.mItems[i];
		}
		Internal.Free(this.mItems);
		this.mItems = nb;
		this.mCap = nc;
	}

	// --- Higher-order functions, the idiomatic instance form (GM-B2) ---------
	// These are generic methods on the generic owner `List<T>` (so they exercise
	// generic-methods B1) taking a uniform function-value (`Func$`) parameter (so
	// they exercise fn-values Slice A). The receiver is the implicit `this`: each
	// method reads `this.mCount`/`this.mItems` directly — no explicit `self`. A
	// capturing closure, a non-capturing lambda, or a method reference all work as
	// the function argument. `xs.Map<R>(f)` mangles to an owner-mono-prefixed
	// symbol like `@List$i32.Map$i32`. (The free static `Functional.Map/Filter/Fold`
	// below are retained for the bare-cross-class call shape; this is the payoff form.)

	// A new `List<R>` holding `f` applied to each element (in order). `R` is the
	// method's own type-param, distinct from the owner's `T`, so `Map` can change
	// the element type.
	public List<R> Map<R>(function R(T) f) {
		List<R> r = new List<R>();
		for (int i = 0; i < this.mCount; i++) {
			r.Add(f(this.mItems[i]));
		}
		return r;
	}

	// A new `List<T>` of the elements for which `pred` holds. Non-generic method
	// on the generic owner — `T` comes from the owner.
	public List<T> Filter(function bool(T) pred) {
		List<T> r = new List<T>();
		for (int i = 0; i < this.mCount; i++) {
			T x = this.mItems[i];
			if (pred(x)) { r.Add(x); }
		}
		return r;
	}

	// Left-fold: thread `seed` through `f(acc, elem)` over every element. `A` is
	// the method's own type-param (the accumulator type).
	public A Fold<A>(A seed, function A(A, T) f) {
		A acc = seed;
		for (int i = 0; i < this.mCount; i++) {
			acc = f(acc, this.mItems[i]);
		}
		return acc;
	}
}

// A by-value enumerator over a List<T>: an index cursor + a borrowed buffer
// pointer + the element count. TOP-LEVEL generic (a sibling of List<T>, NOT
// nested in it) so `index_generic_decls` collects it for monomorphization —
// that walk is member-blind (lower.rs:655-692), so a nested generic enumerator
// would never be instantiated and would lower to the `Ptr` fallback.
//
// It is a VALUE `struct` (not a class): `GetEnumerator()` returns it by value,
// the caller copies it into its own slot, and `MoveNext()` mutates `mIndex` in
// place through `this`. This is the FIRST generic value struct with
// state-mutating instance methods to run on the executable corlib path (R7);
// `enum_manual.bf` proves the ABI in isolation (manual MoveNext/Current, no
// foreach) before IT-T1 layers `foreach` on top. The empty `Dispose` is the
// scope-cleanup hook IT-T1 will call on every loop-exit edge.
// N38: it reads the list itself, so `@x.Remove()` in a `for (let x in list)`
// goes on with the element that took the removed one's place (ported from
// upstream's List.bf, (c) 2019 BeefyTech LLC, MIT).
struct ListEnumerator<T> : IEnumerator<T> {
	List<T> mList;
	int mIndex;       // -1 before the first MoveNext

	public this(List<T> list) { mList = list; mIndex = -1; }

	// Advance the cursor; true while it still points at a valid element. Mutates
	// `mIndex` through `this` — the state mutation that must persist across calls
	// (a reloaded copy would lose the increment and loop forever; R6/R7).
	public bool MoveNext() mut {
		mIndex = mIndex + 1;
		return mIndex < mList.Count;
	}
	public Result<T> GetNext() mut {
		if (!MoveNext()) { return .Err; }
		return .Ok(mList.Ptr[mIndex]);
	}
	// The element the cursor currently points at.
	public T Current {
		get { return mList.Ptr[mIndex]; }
		set { mList.Ptr[mIndex] = value; }
	}
	public int Index { get { return mIndex; } }
	public int Count { get { return mList.Count; } }
	public void Remove() mut {
		mList.RemoveAt(mIndex);
		mIndex = mIndex - 1;
	}
	public void RemoveFast() mut {
		int last = mList.Count - 1;
		if (mIndex < last) { mList.Ptr[mIndex] = mList.Ptr[last]; }
		mList.RemoveAt(last);
		mIndex = mIndex - 1;
	}
	public void Reset() mut { mIndex = -1; }
	// Scope-cleanup hook (no-op for this value enumerator — nothing to free).
	public void Dispose() { }
}

// N3: the heap `IEnumerator<T>` a List hands out through `IEnumerable<T>`.
// Top-level for the same reason as `ListEnumerator<T>` (nested generics are not
// monomorphized). It borrows the list's buffer (no dtor; the list must outlive
// it) — which is also why freeing it through an interface-typed value (no
// `$dtor` slot) is sound.
class ListIterator<T> : IEnumerator<T> {
	T* mItems;
	int mCount;
	int mIndex;

	public this(T* items, int count) {
		this.mItems = items;
		this.mCount = count;
		this.mIndex = 0;
	}

	public Result<T> GetNext() {
		if (this.mIndex >= this.mCount)
			return .Err;
		T v = this.mItems[this.mIndex];
		this.mIndex = this.mIndex + 1;
		return .Ok(v);
	}
}

// Higher-order functions over List<T> — the payoff of lambdas/closures. These
// are free static generics, called bare (`Map<int,int>(xs, f)`) with the
// receiver as an explicit `self` parameter. The idiomatic instance form
// (`xs.Map<R>(f)`) now lives on `List<T>` above (generic-methods B2); these
// static carriers are retained for the bare-cross-class call shape that
// `list_hof.bf`/`closure_arg.bf` exercise. The `function R(T) f` parameter is
// callable inside the body (the higher-order payoff), so each method just walks
// the list applying `f`. Non-capturing lambdas, capturing closures, and method
// references all work as the function argument (uniform function values).
class Functional {
	// A new list holding `f` applied to each element of `self`.
	public static List<R> Map<T, R>(List<T> self, function R(T) f) {
		List<R> r = new List<R>();
		for (int i = 0; i < self.Count(); i++) {
			r.Add(f(self.Get(i)));
		}
		return r;
	}

	// A new list of the elements of `self` for which `pred` holds.
	public static List<T> Filter<T>(List<T> self, function bool(T) pred) {
		List<T> r = new List<T>();
		for (int i = 0; i < self.Count(); i++) {
			T x = self.Get(i);
			if (pred(x)) { r.Add(x); }
		}
		return r;
	}

	// Left-fold: thread `seed` through `f(acc, elem)` over every element.
	public static A Fold<T, A>(List<T> self, A seed, function A(A, T) f) {
		A acc = seed;
		for (int i = 0; i < self.Count(); i++) {
			acc = f(acc, self.Get(i));
		}
		return acc;
	}
}
