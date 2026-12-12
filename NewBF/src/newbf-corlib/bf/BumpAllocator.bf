// NewBF corlib — System.BumpAllocator (N38), after Beef's corlib
// BumpAllocator.bf, Copyright (c) 2019 BeefyTech LLC (MIT): memory handed out
// from pools and freed all at once with the allocator. `new:bump C()` puts an
// object in it; unless `DestructorHandling` is `.Ignore`, the objects'
// destructors run when the allocator is deleted.
// Left out of a program that does not name it.
class BumpAllocator {
	public enum DestructorHandlingKind {
		case Allow;
		case Fail;
		case Ignore;
	}

	List<uint8*> mPools = new List<uint8*>() ~ delete _;
	List<Object> mObjects = new List<Object>() ~ delete _;
	uint8* mCurPtr;
	uint8* mCurEnd;
	int mTotal;

	public DestructorHandlingKind DestructorHandling = .Allow;
	public int PoolSizeMin = 4 * 1024;
	public int PoolSizeMax = 64 * 1024;

	public this() { }
	public this(DestructorHandlingKind destructorHandling) { DestructorHandling = destructorHandling; }

	public ~this() {
		for (let obj in mObjects) { delete:null obj; }
		for (let pool in mPools) { Internal.StdFree(pool); }
	}

	uint8* AddPool(int size) {
		uint8* pool = (uint8*)Internal.StdMalloc(size);
		Internal.MemSet(pool, 0, size);
		mPools.Add(pool);
		mTotal += size;
		return pool;
	}

	public void* Alloc(int size, int align) {
		int at = ((int)(void*)mCurPtr + align - 1) & ~(align - 1);
		if (mCurPtr == null || at + size > (int)(void*)mCurEnd) {
			int poolSize = PoolSizeMin * (mPools.Count + 1);
			if (poolSize > PoolSizeMax) { poolSize = PoolSizeMax; }
			// A large one has a block of its own; the pool goes on.
			if (size > poolSize / 2) { return AddPool(size); }
			mCurPtr = AddPool(poolSize);
			mCurEnd = mCurPtr + poolSize;
			at = (int)(void*)mCurPtr;
		}
		mCurPtr = (uint8*)(void*)(at + size);
		return (void*)at;
	}

	public void* AllocObject(TypeInstance type, int size) {
		void* p = Alloc(size, 16);
		if (DestructorHandling != .Ignore) { mObjects.Add(Internal.UnsafeCastToObject(p)); }
		return p;
	}

	// The memory goes with the allocator.
	public void Free(void* ptr) { }

	public int GetTotalAllocSize() { return mTotal; }
	public int GetAllocSize() { return mTotal - ((int)(void*)mCurEnd - (int)(void*)mCurPtr); }
}

// Upstream's list whose items come from an allocator. NewBF's come from the
// heap: delete it (`delete:alloc list`) to free them.
class ListWithAlloc<T> : List<T> {
	public this(Object alloc) { }
}

class StringWithAlloc : String {
	public this(Object alloc) { }
}
