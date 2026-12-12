// expect: 0
// N31: anonymous types in member position. `[Union] struct { … } mVals;`
// is a field of a type declared in place; `enum { Left, Right }` can be a
// method's or property's type; a name-less `[Union] public struct { … };`
// member forwards its fields to the owner.
using System;

struct StructA
{
	public [Union] struct { public int mX, mY; } mVals;

	public enum { Left, Right } GetDirection() => .Right;

	public enum : int { A, B, C } Val => .C;
}

struct StructB
{
	[Union]
	public struct
	{
		public int mX;
		public int mY;
	};
	public int mZ;
}

class Program
{
	public static int32 Main()
	{
		int32 bad = 0;
		StructA sa = default;
		sa.mVals.mX = 123;
		if (sa.mVals.mY != 123) bad |= 1;
		if (sa.GetDirection() != .Right) bad |= 2;
		if (sa.Val != .C) bad |= 4;

		StructB sb = default;
		sb.mX = 345;
		sb.mZ = 7;
		if (sb.mY != 345 || sb.mZ != 7) bad |= 8;
		if (sizeof(StructB) != 16) bad |= 16;
		return bad;
	}
}
