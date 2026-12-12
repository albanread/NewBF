// NewBF corlib — System.Array: what upstream's `Array` does to a `T[]`.
// (A program that does not name it is compiled without it.)
static class Array {
	// In place, by a comparison that gives less than 0, 0 or more; two that are
	// equal keep their order.
	public static void Sort<T>(T[] array, delegate int(T a, T b) comp) {
		int n = array.Count;
		if (n < 2) { return; }
		T* to = (T*)Internal.Malloc(n * sizeof(T));
		for (int width = 1; width < n; width *= 2) {
			for (int lo = 0; lo < n; lo += width * 2) {
				int mid = lo + width < n ? lo + width : n;
				int hi = mid + width < n ? mid + width : n;
				int a = lo;
				int b = mid;
				for (int k = lo; k < hi; k++) {
					if (a < mid && (b >= hi || comp(array[b], array[a]) >= 0)) { to[k] = array[a]; a++; }
					else { to[k] = array[b]; b++; }
				}
			}
			for (int k = 0; k < n; k++) { array[k] = to[k]; }
		}
		Internal.Free(to);
	}
	public static int IndexOf<T>(T[] array, T value) {
		for (int i = 0; i < array.Count; i++) {
			if (array[i] == value) { return i; }
		}
		return -1;
	}
	public static void Reverse<T>(T[] array) {
		for (int i = 0, j = array.Count - 1; i < j; i++, j--) {
			T t = array[i];
			array[i] = array[j];
			array[j] = t;
		}
	}
}
