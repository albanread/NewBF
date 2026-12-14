// expect: 42
// N45: a struct is made where it is kept, `[Align]` of a field, `readonly` in a
// primary constructor, a StringView as a `Span<T>`, and a static method that
// stands beside an instance method of its name.
using System;

struct Here
{
	public int mA = 5;
	public static Here* sAt;
	public this() { sAt = &this; }
	public this(int a) { sAt = &this; mA = a; }
}

struct Holder
{
	public int mKept = ?;
	public Here mHere = .();
	public Here mNamed = Here(7);
	public this() { mKept++; }
}

class Owner { public int mX; public Here mHere = .(9); }

struct Fixed : this(readonly int a, int b)
{
	public int c;
	this { c = 100; }
}

[Align(16)]
struct Wide { public int32 mA; [Align(8)] public int8 mB; }
[Align(16), Ordered]
struct InOrder { public int32 mA; [Align(8)] public int8 mB; }
[Align(alignof(T))]
struct Like<T> { public int8 mA; }

class Pick
{
	public int Test<T>(T v) { return 11; }
	static int Test<T, T2>(T v) where T : Span<T2> { return 22; }
	public static int Go()
	{
		StringView sv = "Hey";
		return Test(sv);
	}
	public int Own() { return Test(3); }
}

class Program
{
	static int Main()
	{
		Here h = .();
		if (Here.sAt != &h) return 1;
		Holder o = .();
		if (Here.sAt != &o.mNamed || o.mNamed.mA != 7 || o.mHere.mA != 5) return 2;
		o.mKept = 300;
		o.this();
		if (o.mKept != 301 || Here.sAt != &o.mNamed) return 3;
		h.this(h.mA + 1);
		if (h.mA != 6) return 4;
		let c = scope Owner();
		if (Here.sAt != &c.mHere || c.mHere.mA != 9) return 5;
		for (int i < 3)
		{
			Here each = .(i);
			if (each.mA != i || Here.sAt != &each) return 6;
		}

		Fixed f = .(1, 2);
		[IgnoreErrors]
		{
			f.a += 10;
			f.b += 10;
		}
		if (f.a != 1 || f.b != 12 || f.c != 100) return 7;

		if (sizeof(Wide) != 8 || alignof(Wide) != 16 || strideof(Wide) != 16) return 8;
		if (sizeof(InOrder) != 9 || strideof(InOrder) != 16) return 9;
		if (sizeof(Like<int32>) != 1 || alignof(Like<int32>) != 4 || strideof(Like<int64>) != 8) return 10;
		Wide[3] w = default;
		w[1].mA = 70000; w[1].mB = -3; w[2].mB = 4;
		if (w[1].mA != 70000 || w[1].mB != -3 || w[0].mA != 0 || (int)&w[1] % 16 != 0) return 11;

		if (Pick.Go() != 22 || scope Pick().Own() != 11) return 12;
		return 42;
	}
}
