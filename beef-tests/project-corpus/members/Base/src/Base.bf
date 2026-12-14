using System;

interface ISized
{
	int32 Units(int32 of);
}

// The types that the other projects add to.
class Shape
{
	public int32 mId = 5;
	public String mName = new String("shape") ~ delete _;
	public static int32 sMade;

	public this() { sMade++; }
	public this(int32 id) { mId = id; }

	public int32 Area() => 1;
	public virtual int32 Sides() => 0;
	// What a project that this one does not see adds is not meant here.
	public int32 AreaTwice() => Area() * 2;
	public static int32 Tell(Object o) => 100;
	public static int32 Via(ISized s) => s.Units(2);
}

struct Pair
{
	public int32 mA = 1;
}

class Box<T>
{
	public T mItem;
}

class Plain
{
	public int32 mP = 1;
}

class Calls
{
	public static int32 Ask<T>(T v) where T : var => Shape.Tell(v);
}
