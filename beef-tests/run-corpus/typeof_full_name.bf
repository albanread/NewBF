// expect: 0
// N30: `typeof(T).GetFullName(str)` appends T's full name: namespace and
// enclosing types, type arguments, tuple element names, pointers, arrays
// and sized arrays; `.. scope .()` gives the string back.
using System;

namespace Shapes
{
	class Program
	{
		struct Pair
		{
			public int32 mA;
		}

		class Box<T>
		{
			public T mValue;
		}

		public static int32 Main()
		{
			int32 bad = 0;
			String s = scope .();
			typeof(Box<int32>).GetFullName(s);
			if (s != "Shapes.Program.Box<int32>") { bad |= 1; }
			(int32 a, float b) named = (1, 2.0f);
			(int32, int32) bare = (3, 4);
			if (typeof(decltype(named)).GetFullName(.. scope .()) != "(int32 a, float b)") { bad |= 2; }
			if (typeof(decltype(bare)).GetFullName(.. scope .()) != "(int32, int32)") { bad |= 4; }
			if (typeof(Box<Pair>*).GetFullName(.. scope .()) != "Shapes.Program.Box<Shapes.Program.Pair>*") { bad |= 8; }
			if (typeof(int32[2][3]).GetFullName(.. scope .()) != "int32[2][3]") { bad |= 16; }
			if (typeof(int32[]).GetFullName(.. scope .()) != "int32[]") { bad |= 32; }
			return bad;
		}
	}
}
