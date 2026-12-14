// NewBF corlib: System.Collections.ICollection (N43), by upstream Beef's names
// (BeefLibs, MIT, Copyright (c) 2019 BeefyTech LLC), read only by a program
// that names it, so a `List` pays nothing for it elsewhere.
interface ICollection<T> {
	int Count { get; }
	void Add(T item);
	void Clear();
	bool Contains(T item);
	void CopyTo(Span<T> span);
	bool Remove(T item);
}

extension List<T> : ICollection<T> { }
