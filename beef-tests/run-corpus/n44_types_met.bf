// expect: 0
// N44: what a value is, where two types meet or a method inside a method says.
using System;

interface INumber { int Get(); }
class Four : INumber { public int Get() => 4; }
static { static Four sFour = new .() ~ delete _; static int Nine => 9; }

class Program
{
	static bool Is<T>(T v, StringView name) => typeof(T).GetName(.. scope .()) == name;
	static int Size<T>(T v) => sizeof(T);

	static Result<INumber> Find(Four f) { return f; }
	static Result<INumber, int> Find2(Four f) => f;
	static Result<int?> Maybe(int8 n) { return n; }

	static int Main()
	{
		bool yes = sFour.Get() == 4;

		// `c ? a : b`: the second as the first, or the first as the second.
		int8 i = -5; int32 m = 3; int64 l = 4; double d = 1.5;
		if (!Is(yes ? i : l, "int64") || !Is(yes ? i : m, "int32") || !Is(yes ? m : 1, "int32") || !Is(yes ? d : 1f, "double")) return 1;
		let a = yes ? i : l;
		if (a != -5 || sizeof(decltype(a)) != 8) return 2;
		let t = yes ? ((int8)1, 2) : ((int8)3, 4);
		if (Size(t) != 9 || t.1 != 2 || Size(yes ? ((int8)1, 2) : ((int8)3, 4)) != 9) return 3;
		int? none = null;
		let n = yes ? none : 5;
		if (n.HasValue) return 4;

		// What a local function gives out, and what a local mixin ends with.
		void Out(out int16 v) { v = 5; }
		Out(let w);
		if (Size(w) != 2 || w != 5) return 5;
		mixin Next(int32 v) { v + 1 }
		mixin Same(var v) { v }
		if (Size(Next!(4)) != 4 || Size(Same!((1, 'a'))) != 9 || Next!(4) != 5) return 6;
		Four f = null;
		mixin Set(ref Four v) { v = sFour; }
		Set!(ref f);
		mixin Add(int v) { v + Nine }
		if (f != sFour || Add!(1) != 10) return 7;

		if (Find(sFour).Value.Get() != 4 || Find2(sFour).Value.Get() != 4 || Maybe(7).Value.Value != 7) return 8;
		return 0;
	}
}
