// NewBF corlib — System.Array: what upstream's `Array` does to a `T[]`.
// (A program that does not name it is compiled without it.)
//
// `Copy`, `Clear`, `BinarySearch` and `Reverse` of a part are ported from
// upstream Beef corlib src/Array.bf.
// Copyright (c) 2019 BeefyTech LLC (MIT License; see beef-tests/UPSTREAM-LICENSE.txt).
static class Array {
	// In place, by a comparison that gives less than 0, 0 or more; two that are
	// equal keep their order.
	public static void Sort<T>(T[] array, delegate int(T a, T b) comp) {
		int n = array.Count;
		if (n < 2) { return; }
		T* to = (T*)Internal.Malloc(n * strideof(T));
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
	public static void Copy<T, T2>(T[] from, T2[] to, int length) where T : var where T2 : var {
		Copy<T, T2>(from, 0, to, 0, length);
	}
	public static void Copy<T, T2>(T[] from, int fromOffset, T2[] to, int toOffset, int length) where T : var where T2 : var {
		Runtime.Assert(fromOffset >= 0 && toOffset >= 0 && length >= 0 && fromOffset + length <= from.Count && toOffset + length <= to.Count, "Array.Copy: no room");
		if ((void*)&to[0] == (void*)&from[0] && toOffset > fromOffset) {
			for (int i = length - 1; i >= 0; i--) { to[i + toOffset] = (T2)from[i + fromOffset]; }
			return;
		}
		for (int i = 0; i < length; i++) { to[i + toOffset] = (T2)from[i + fromOffset]; }
	}
	public static void Clear<T>(T[] array, int index, int length) {
		for (int i = index; i < index + length; i++) { array[i] = default(T); }
	}
	public static int BinarySearch<T>(T[] array, T value) {
		return BinarySearch<T>(array, 0, array.Count, value);
	}
	public static int BinarySearch<T>(T[] array, int index, int length, T value) {
		int lo = 0;
		int hi = length - 1;
		while (lo <= hi) {
			int i = (lo + hi) / 2;
			int c = array[index + i] <=> value;
			if (c == 0) { return i; }
			if (c < 0) { lo = i + 1; } else { hi = i - 1; }
		}
		return ~lo;
	}
	public static int BinarySearch<T>(T[] array, T value, delegate int(T a, T b) comp) {
		int lo = 0;
		int hi = array.Count - 1;
		while (lo <= hi) {
			int i = (lo + hi) / 2;
			int c = comp(array[i], value);
			if (c == 0) { return i; }
			if (c < 0) { lo = i + 1; } else { hi = i - 1; }
		}
		return ~lo;
	}
	public static void Reverse<T>(T[] array, int index, int length) {
		for (int i = index, j = index + length - 1; i < j; i++, j--) {
			T t = array[i];
			array[i] = array[j];
			array[j] = t;
		}
	}
	public static void Reverse<T>(T[] array) {
		for (int i = 0, j = array.Count - 1; i < j; i++, j--) {
			T t = array[i];
			array[i] = array[j];
			array[j] = t;
		}
	}
}
