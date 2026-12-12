// expect: 42
// N27: `T[N](a, b)` builds a fixed-size array (upstream Defaults.bf:43): as
// a parameter's default value converted by an implicit operator, as a local
// initializer, and with `var`.
using System;

class Program
{
	struct StructA
	{
		public int mA = 123;
		public int mB = 234;

		public static implicit operator StructA(float f)
		{
			StructA val = .();
			val.mA = (.)f;
			return val;
		}

		public static implicit operator StructA(float[2] f)
		{
			StructA val = default;
			val.mA = (.)f[0];
			val.mB = (.)f[1];
			return val;
		}
	}

	public static int Default0(StructA sa = 45.6f)
	{
		return sa.mA + sa.mB * 1000;
	}

	public static int Default1(StructA sa = float[2](12.3f, 23.4f))
	{
		return sa.mA + sa.mB * 1000;
	}

	public static int32 Main()
	{
		if (Default0() != 234045) return 1;
		if (Default1() != 23012) return 2;
		float[2] f = float[2](1.5f, 2.5f);
		if (f[0] + f[1] != 4.0f) return 3;
		var a = int32[3](1, 2, 3);
		if (a[0] + a[1] + a[2] != 6) return 4;
		return 42;
	}
}
