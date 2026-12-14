// NewBF corlib — System.Internal: the allocation / memory FFI floor. These
// body-less methods bind to the C runtime via [LinkName]; the rest of corlib
// allocates and copies through here. (See CORETYPES.md.)
class Internal {
	/// `at++` by an operator of an enum's own: `at` is `now`, and was what this gives.
	public static T PutAfter<T>(ref T at, T now) { T was = at; at = now; return was; }
	[LinkName("malloc")] public static extern void* Malloc(int size);
	[LinkName("free")] public static extern void Free(void* ptr);
	// N21: upstream's names for the C allocator.
	[LinkName("malloc")] public static extern void* StdMalloc(int size);
	[LinkName("free")] public static extern void StdFree(void* ptr);
	public static void FatalError(String error, int32 stackOffset = 0) { Runtime.FatalError(error); }
	public static int32 CStrLen(char8* str) { int32 n = 0; while (str[n] != '\0') { n++; } return n; }
	[LinkName("memcpy")] public static extern void* MemCpy(void* dest, void* src, int n);
	[LinkName("memmove")] public static extern void* MemMove(void* dest, void* src, int n);
	[LinkName("memset")] static extern void* c_memset(void* dest, int32 val, int n);
	[LinkName("memcmp")] static extern int32 c_memcmp(void* a, void* b, int n);
	// Upstream's signatures: `MemSet(void* addr, uint8 val, int length)` and
	// `MemCmp(void*, void*, int) -> int` (unsigned byte order, as C's memcmp).
	public static void MemSet(void* addr, uint8 val, int length) { if (length > 0) { c_memset(addr, (int32)val, length); } }
	public static int MemCmp(void* a, void* b, int length) { if (length <= 0) { return 0; } return (int)c_memcmp(a, b, length); }

	/// N36: whether two delegates do the same: the same code, and the same
	/// object or the same captured values. A closure's captures are told by
	/// the low bit of the target; their byte size comes before them.
	public static bool DelegateEquals(void* codeA, void* targetA, void* codeB, void* targetB) {
		if (codeA != codeB) { return false; }
		if (targetA == targetB) { return true; }
		int a = (int)targetA;
		int b = (int)targetB;
		if ((a & 1) == 0 || (b & 1) == 0) { return false; }
		int size = *(int*)(void*)(a - 1);
		if (size != *(int*)(void*)(b - 1)) { return false; }
		return MemCmp((void*)(a + 7), (void*)(b + 7), size) == 0;
	}

	// N29: an object's address, and back (upstream's unchecked casts).
	public static void* UnsafeCastToPtr(Object obj) { return (void*)obj; }
	public static Object UnsafeCastToObject(void* ptr) { return (Object)ptr; }

	// NUL-terminated byte compare of two C-strings (`char8*`). Returns true iff
	// both run the same bytes up to and including the terminating 0. This is the
	// natural comparison for string LITERALS (which lower to `char8*`) and for
	// `Type.GetName()` (also a `char8*`) — String.Equals compares String OBJECTS,
	// not raw buffers (reflection.md §5.6). Used by the reflect_typeof_name gate.
	public static bool StrEq(char8* a, char8* b) {
		int i = 0;
		while (a[i] != 0 && b[i] != 0) {
			if (a[i] != b[i]) { return false; }
			i = i + 1;
		}
		return a[i] == b[i];
	}
}

// N29: upstream's System.GC surface. NewBF frees by ownership (new/delete,
// scope), so there is no collector to run: Collect does nothing.
static class GC {
	public static void Collect(bool async = true) { }
}

// System.Object (N36). Any class is an `Object` to the compiler without
// deriving from it, and a value is boxed into one with its type kept. The
// bodies here are replaced by the compiler: each calls the method of the
// object's own class (or boxed value's type), and else does the default, the
// type's name and the reference.
class Object {
	public void ToString(String strBuffer) { }
	public int GetHashCode() { return 0; }
}

// N42: `new [&] () => A ~ B`. The captures of the first lambda begin with
// their size, whose low bit tells that the address of a `B` follows them.
static class __NewBFLambdaEnd {
	struct End { public delegate void() mCall; }
	static End** Place(void* captures) { return (End**)((uint8*)captures + 8 + (*(int*)captures & ~7)); }
	public static T Of<T>(T of, delegate void() end) {
		T f = of;
		End* e = new End();
		e.mCall = end;
		*Place((uint8*)((void**)&f)[1] - 1) = e;
		return f;
	}
	public static void Free(void* captures) {
		if ((*(int*)captures & 1) != 0) {
			End* e = *Place(captures);
			e.mCall();
			delete e.mCall;
			delete e;
		}
		delete (uint8*)captures;
	}
}

// N42: the elements of `new T[n]*(a, b)`.
static class __NewBFFill {
	public static T* Of<T>(T* p, T[] v) {
		for (int i < v.Count) p[i] = v[i];
		delete v;
		return p;
	}
}

// N30: `append T[n]*` in a constructor. Upstream puts the block inside the
// object; NewBF allocates it zeroed, links it to the class's hidden chain
// field (`head`), and that field's destructor frees the chain with the
// object. Each block starts with a 16-byte link (the previous block).
// N45: the allocator of `append T(…)` in a constructor: room that goes with
// the object (`delete:append t` runs only the destructor).
struct __NewBFAppendRoom {
	public void* mHead;
	public void* Alloc(int size, int align) mut { return __NewBFAppendChain.Alloc(&mHead, size); }
	public void Free(void* p) { }
}

static class __NewBFAppendChain {
	public static void* Alloc(void** head, int size) {
		void* p = Internal.Malloc(size + 16);
		Internal.MemSet(p, 0, size + 16);
		*(void**)p = *head;
		*head = p;
		return (uint8*)p + 16;
	}
	public static void Free(void* head) {
		void* p = head;
		while (p != null) {
			void* next = *(void**)p;
			Internal.Free(p);
			p = next;
		}
	}
}
