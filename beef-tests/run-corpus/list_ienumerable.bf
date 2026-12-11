// expect: 70
// N3 task 3: corlib `List<T> : IEnumerable<T>`. A List used as
// `IEnumerable<T>` dispatches the explicit `IEnumerable<T>.GetEnumerator()`
// (a heap `ListIterator<T>`, freed by the loop); a plain List `foreach` still
// takes the Count/Get fast path. Two element types: int32 and int16.
class Program {
	static int32 Sum32(IEnumerable<int32> xs) {
		int32 s = 0;
		for (var x in xs)
			s += x;
		return s;
	}
	static int32 Count16(IEnumerable<int16> xs) {
		int32 n = 0;
		for (var x in xs)
			n += (int32)x;
		return n;
	}
	public static int32 Main() {
		List<int32> a = new List<int32>();
		a.Add(5);
		a.Add(10);
		a.Add(15);
		List<int16> b = new List<int16>();
		b.Add(3);
		b.Add(7);
		int32 direct = 0;
		for (var x in a)
			direct += x;                   // fast path: 30
		IEnumerable<int32> ia = a;
		int32 r = Sum32(ia) + Count16(b) + direct;   // 30 + 10 + 30
		delete a;
		delete b;
		return r;
	}
}
