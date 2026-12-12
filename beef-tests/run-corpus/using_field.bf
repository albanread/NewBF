// expect: 0
// N31: `using` fields. The members of a `using` field's (or property's)
// type are members of the owner: fields and properties read and write
// through it, methods call through it, statics are reached through the
// type, and members forwarded into a type are forwarded on again. A
// name-less `public using Coords;` forwards too, an enum reached through
// `using` gives its properties, `Underlying` and `UnderlyingRef`, and a
// struct compares with `== .(…)` built as the other side's type.
using System;

class ClassA { public int mA0 = 1; public static int sA0 = 2; }
class ClassB { public int mB0 = 3; public static int sB0 = 4; }

class ClassC
{
	public int mC0 = 12;
	public int mC1 = 23;
	public int PropC0 => 123;
	public int MethodC0() => 234;
	public int Add(int a, int b) => a + b + mC1;
	using public static ClassA sA = new .() ~ delete _;
	ClassB sB = new .() ~ delete _;
	using public ClassB B => sB;
}

class ClassD
{
	public using protected append ClassC mC;
	private using append ClassC mC2;
	public int mD0 = 34;
	public this() { mC.mC0 += 10000; mC2.mC0 += 20000; }
	public int Own() => mC0 + mC2.mC0;
}

[Union]
struct Vector2
{
	public struct Coords : this(float mX, float mY);
	public float[2] mValues;
	using public Coords mCoords;
	public this(float x, float y) { mX = x; mY = y; }
}

[Union]
struct Vector2b
{
	public struct Coords : this(float mX, float mY);
	public float[2] mValues;
	public using Coords;
	public this(float x, float y) { mX = x; mY = y; }
}

enum EnumA { case Zero; case One; public int PropE0 => 100; }
struct EnumHolder { using public EnumA mEnum; }

class Program
{
	public static int32 Main()
	{
		int32 bad = 0;
		ClassD cd = scope .();
		if (cd.mC0 != 10012) bad |= 1;
		cd.mC0 = 123;
		if (cd.mC.mC0 != 123 || cd.mC1 != 23) bad |= 1;
		if (cd.PropC0 != 123 || cd.MethodC0() != 234) bad |= 2;
		if (cd.Add(1, 2) != 26) bad |= 2;
		if (cd.mD0 != 34 || cd.Own() != 123 + 20012) bad |= 4;
		if (ClassD.sA0 != 2 || ClassD.sB0 != 4) bad |= 8;
		ClassD.sA0 = 5;
		if (ClassA.sA0 != 5) bad |= 8;
		if (cd.mB0 != 3) bad |= 16;

		Vector2 vec = .(1.2f, 2.3f);
		if (sizeof(Vector2) != 8) bad |= 32;
		if (vec.mX != 1.2f || vec.mY != 2.3f) bad |= 64;
		if (vec.mCoords != .(1.2f, 2.3f) || !(vec.mCoords == .(1.2f, 2.3f))) bad |= 128;
		if (vec.mValues[0] != 1.2f || vec.mValues[1] != 2.3f) bad |= 256;
		vec.mY = 4;
		if (vec.mValues[1] != 4) bad |= 256;

		Vector2b vecb = .(1.2f, 2.3f);
		if (sizeof(Vector2b) != 8 || vecb.mX != 1.2f || vecb.mY != 2.3f) bad |= 512;
		if (vecb.mValues[0] != 1.2f || vecb.mValues[1] != 2.3f) bad |= 512;

		EnumA e = .One;
		if (e.PropE0 != 100) bad |= 1024;
		EnumHolder eh = .();
		eh.mEnum = .One;
		if (eh.PropE0 != 100 || eh.Underlying != 1) bad |= 2048;
		eh.UnderlyingRef = 0;
		if (eh.mEnum != .Zero) bad |= 4096;
		return bad;
	}
}
