// expect: 42
// N45: objects that a constructor makes with `append`, in room that goes with
// the owner; an allocator that is a struct; CreateObject with an allocator.
using System;
using System.Collections;

class Part
{
	public static int sGone;
	public Object mTag;
	public int mSize = 3;
	public this() { }
	public this(int size) { mSize = size; }
	public ~this() { sGone += mSize; }
}

class Plain { public int32 mN = 4; }

class Owner
{
	public Part mA;
	public Part mB ~ delete:append _;
	public Plain mC;

	[AllowAppend]
	public this() : this(5) { }

	[AllowAppend]
	public this(int size)
	{
		Part a = append Part();
		Part b = append Part(size);
		mA = a;
		mB = b;
		mC = append Plain();
	}
}

struct Counted : IRawAllocator
{
	public int mGiven;
	public int mBack;
	public void* Alloc(int size, int align) mut { mGiven++; return Internal.StdMalloc(size); }
	public void Free(void* p) mut { mBack++; Internal.StdFree(p); }
}

class Room : IRawAllocator
{
	public int mGiven;
	public void* Alloc(int size, int align) { mGiven++; return Internal.StdMalloc(size); }
	public void Free(void* p) { mGiven--; Internal.StdFree(p); }
}

class Program
{
	static int Main()
	{
		{
			let o = scope Owner();
			if (o.mA.mSize != 3 || o.mB.mSize != 5 || o.mA.mTag != null || o.mC.mN != 4) return 1;
			let p = scope Owner(7);
			if (p.mB.mSize != 7) return 2;
		}
		// The destructor of `mB` alone was asked for.
		if (Part.sGone != 12) return 3;

		Counted c = .();
		Part x = new:c Part(8);
		Part y = new:c .(9);
		if (c.mGiven != 2 || x.mSize + y.mSize != 17) return 4;
		delete:c x;
		delete:c y;
		if (c.mBack != 2 || Part.sGone != 29) return 5;

		Room room = scope .();
		Owner made = (Owner)typeof(Owner).CreateObject(room).Value;
		if (room.mGiven != 1 || made.mB.mSize != 5) return 6;
		delete:room made;
		if (room.mGiven != 0) return 7;
		if (typeof(int).CreateObject(room) case .Ok) return 8;
		Console.WriteLine(Part.sGone);
		return 42;
	}
}
