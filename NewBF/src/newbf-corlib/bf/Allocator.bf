// NewBF corlib — custom allocator interfaces (N22).
//
// The shapes of upstream Beef's `IRawAllocator` / `ITypedAllocator`
// (corlib/src/Allocator.bf, MIT, Copyright (c) 2019 BeefyTech LLC). A
// `new:alloc T()` asks `alloc` for the object's memory (`AllocObject`, else
// `AllocTyped`, else `Alloc`) and `delete:alloc obj` gives it back with
// `Free`. Such an object never meets the memory guard.
interface IRawAllocator
{
	void* Alloc(int size, int align);
	void Free(void* ptr);
}

interface ITypedAllocator : IRawAllocator
{
	void* AllocTyped(Type type, int size, int align);
}
