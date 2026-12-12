// expect: 0
// N22: custom allocators. `new:alloc T()` asks `alloc` for the object's
// memory (`AllocObject(TypeInstance, size)`, else `Alloc(size, align)`), and
// `delete:alloc obj` runs the destructors, then `alloc.Free(obj)`
// (upstream CustomObjectAlloc, AppendDebugInfo). `TypeInstance.InstanceSize`.
class Program {
	static int sDtors;
	class GuardAlloc {
		const int GuardSize = 64;
		public int mAllocs;
		public int mFrees;
		public int mLastSize;
		public uint8* mLastPtr;
		public void* Alloc(int size, int align) {
			mAllocs++;
			mLastSize = size;
			mLastPtr = (uint8*)Internal.StdMalloc(size + GuardSize);
			Internal.MemSet(mLastPtr, 0xCC, size);
			Internal.MemSet(mLastPtr + size, 0, GuardSize);
			return mLastPtr;
		}
		public void Free(void* ptr) { mFrees++; Internal.StdFree(ptr); }
		public bool GuardIntact() {
			for (int i < GuardSize)
				if (mLastPtr[mLastSize + i] != 0)
					return false;
			return true;
		}
	}
	class ObjAllocator {
		public Type mLastType;
		public int mLastSize;
		public void* AllocObject(TypeInstance type, int size) {
			mLastType = type;
			mLastSize = size;
			uint8* p = (uint8*)Internal.StdMalloc(size);
			Internal.MemSet(p, 0, type.InstanceSize);
			return p;
		}
		public void Free(void* ptr) { Internal.StdFree(ptr); }
	}
	class ClassA {
		public int mA = 123;
		public int mB;
		public ~this() { sDtors++; }
	}
	class ClassB : ClassA {
		public int mC = 7;
		public virtual int Get() { return mA + mC; }
	}
	public static int32 Main() {
		int bad = 0;
		GuardAlloc alloc = scope .();
		ClassA ca = new:alloc ClassA();
		if (ca.mA != 123 || ca.mB != 0) { bad |= 1; }
		if (!alloc.GuardIntact() || alloc.mAllocs != 1) { bad |= 2; }
		if (alloc.mLastSize != typeof(ClassA).InstanceSize) { bad |= 4; }
		delete:alloc ca;
		if (alloc.mFrees != 1 || sDtors != 1) { bad |= 8; }
		ObjAllocator oa = scope .();
		ClassB cb = new:oa ClassB();
		if (oa.mLastType != typeof(ClassB) || cb.Get() != 130) { bad |= 16; }
		delete:oa cb;
		if (sDtors != 2) { bad |= 32; }
		// The default allocator (and its guard) is untouched beside them.
		ClassA d = new ClassA();
		delete d;
		if (sDtors != 3) { bad |= 64; }
		// `delete:null` runs the destructors and frees nothing.
		ClassA e = new:alloc ClassA();
		delete:null e;
		if (sDtors != 4 || alloc.mFrees != 1) { bad |= 128; }
		alloc.Free(Internal.UnsafeCastToPtr(e));
		return (int32)bad;
	}
}
