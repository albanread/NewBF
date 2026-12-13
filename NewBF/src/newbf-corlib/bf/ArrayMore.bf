// NewBF corlib (N40): what an array does itself, `array.CopyTo(other)`: the
// compiler gives the array as the first argument.
static class ArrayOps {
	public static int IndexOf<T>(T[] array, T value) {
		for (int i = 0; i < array.Count; i++) {
			if (array[i] == value) { return i; }
		}
		return -1;
	}
	public static int IndexOfStrict<T>(T[] array, T value) {
		for (int i = 0; i < array.Count; i++) {
			if (array[i] === value) { return i; }
		}
		return -1;
	}
	public static bool Contains<T>(T[] array, T value) { return IndexOf<T>(array, value) >= 0; }
	public static bool ContainsStrict<T>(T[] array, T value) { return IndexOfStrict<T>(array, value) >= 0; }
	public static void SetAll<T>(T[] array, T value) {
		for (int i = 0; i < array.Count; i++) { array[i] = value; }
	}
	public static T* CArray<T>(T[] array) { return (T*)array; }
	static void Copy<T>(T* from, int size, int at, T* to, int room, int length) {
		Runtime.Assert(at >= 0 && length >= 0 && at + length <= size && length <= room, "CopyTo: no room");
		Internal.MemMove(to, from + at, length * strideof(T));
	}
	public static void CopyTo<T>(T[] array, Span<T> to) {
		Copy<T>((T*)array, array.Count, 0, to.Ptr, to.Length, array.Count);
	}
	public static void CopyTo<T>(T[] array, Span<T> to, int from) {
		Copy<T>((T*)array, array.Count, from, to.Ptr, to.Length, array.Count - from);
	}
	public static void CopyTo<T>(T[] array, Span<T> to, int from, int length) {
		Copy<T>((T*)array, array.Count, from, to.Ptr, to.Length, length);
	}
	public static void CopyTo<T>(T[] array, T[] to, int from, int at, int length) {
		Runtime.Assert(at >= 0, "CopyTo: no room");
		Copy<T>((T*)array, array.Count, from, (T*)to + at, to.Count - at, length);
	}
}

// The same of a fixed-size array (N42), as upstream's SizedArray.
static class SizedOps {
	public static int IndexOf<T>(Span<T> array, T value) {
		for (int i = 0; i < array.Length; i++) {
			if (array[i] == value) { return i; }
		}
		return -1;
	}
	public static int IndexOfStrict<T>(Span<T> array, T value) {
		for (int i = 0; i < array.Length; i++) {
			if (array[i] === value) { return i; }
		}
		return -1;
	}
	public static bool Contains<T>(Span<T> array, T value) { return IndexOf<T>(array, value) >= 0; }
	public static bool ContainsStrict<T>(Span<T> array, T value) { return IndexOfStrict<T>(array, value) >= 0; }
	public static void SetAll<T>(Span<T> array, T value) {
		for (int i = 0; i < array.Length; i++) { array[i] = value; }
	}
}
