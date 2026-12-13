// N41: what upstream refuses and NewBF let by.
using System;
using System.Collections;

namespace Other
{
	class Thing { public static int V() { return 1; } }
	struct Pair<T> { public T mA; }
	enum Kind { A }
}

namespace Far.Deep
{
	class Well { }
}

namespace N
{
	enum Day { Monday }
	class Program
	{
		static Thing sThing;	// refuse: the type `Thing` is in the namespace `Other`
		static Other.Thing sGood;
		static Pair<int> sPair;	// refuse: the type `Pair` is in the namespace `Other`

		static int Truth<T>(T v)
		{
			if (v) { return 1; }	// refuse: cannot convert `T` to `bool`
			return 0;
		}
		static int Number<T>(T v)
		{
			int n = v;	// refuse: cannot convert `T` to `int`
			return n;
		}
		static int Asked<T>(T v) where T : var
		{
			if (v) { return 1; }
			return 0;
		}
		static void Show(Span<Other.Kind> s) { }

		public static int32 Main()
		{
			int a = Thing.V();	// refuse: the type `Thing` is in the namespace `Other`
			int b = Other.Thing.V();
			let w = new Well();	// refuse: the type `Well` is in the namespace `Far.Deep`
			let x = scope Far.Deep.Well();
			String s = "abc";
			int32 at = s.IndexOf('b');	// refuse: cannot convert `int` to `int32`
			int32 sum = 1;
			sum = sum + s[0];	// refuse: cannot convert `char8` to `int32`
			int n = 1;
			int8 c = n + s[0];	// refuse: cannot convert `char8` to `int8`
			int z = 10 / 0;	// refuse: division by zero
			Day[] days = scope .(.Monday);
			Show(days);	// refuse: cannot convert `Day[]` to `Span<Kind>`
			return (int32)(a + b + at + sum + c + z);
		}
	}
}
