// expect: 0
// N23: an allocator held as an interface. `new:alloc T()` and
// `delete:alloc obj` dispatch `AllocTyped`/`Alloc`/`Free` through the
// interface's slots (N22 quietly used the default heap instead), and a raw
// `new:alloc T[n]*` block asks `Alloc(size, align)`.
class Program {
	static int sDtors;
	class Counting : IRawAllocator {
		public int mAllocs;
		public int mFrees;
		public int mLastSize;
		public void* Alloc(int size, int align) {
			mAllocs++;
			mLastSize = size;
			uint8* p = (uint8*)Internal.StdMalloc(size);
			Internal.MemSet(p, 0xAB, size);
			return p;
		}
		public void Free(void* ptr) { mFrees++; Internal.StdFree(ptr); }
	}
	class Typed : ITypedAllocator {
		public int mTyped;
		public Type mLastType;
		public void* Alloc(int size, int align) { return Internal.StdMalloc(size); }
		public void* AllocTyped(Type type, int size, int align) {
			mTyped++;
			mLastType = type;
			return Internal.StdMalloc(size);
		}
		public void Free(void* ptr) { mTyped += 100; Internal.StdFree(ptr); }
	}
	class Node {
		public int mV = 41;
		public int mZ;
		public ~this() { sDtors++; }
	}
	static Node Make(IRawAllocator alloc) {
		return new:alloc Node();
	}
	public static int32 Main() {
		int bad = 0;
		Counting c = scope .();
		IRawAllocator ia = c;
		Node n = new:ia Node();
		if (n.mV != 41 || n.mZ != 0) { bad |= 1; }
		if (c.mAllocs != 1 || c.mLastSize != typeof(Node).InstanceSize) { bad |= 2; }
		delete:ia n;
		if (c.mFrees != 1 || sDtors != 1) { bad |= 4; }
		Node m = Make(c);
		if (c.mAllocs != 2 || m.mV != 41) { bad |= 8; }
		delete:c m;
		if (c.mFrees != 2 || sDtors != 2) { bad |= 16; }
		int32* block = new:ia int32[4]*;
		if (c.mAllocs != 3 || c.mLastSize != 16 || block[3] != 0) { bad |= 32; }
		delete:ia block;
		if (c.mFrees != 3) { bad |= 64; }
		Typed t = scope .();
		ITypedAllocator it = t;
		Node k = new:it Node();
		if (t.mTyped != 1 || t.mLastType != typeof(Node) || k.mV != 41) { bad |= 128; }
		delete:it k;
		if (t.mTyped != 101 || sDtors != 3) { bad |= 256; }
		return (int32)bad;
	}
}
