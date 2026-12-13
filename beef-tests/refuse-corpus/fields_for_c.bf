using System;

// N42: the fields of a struct lie widest first, as upstream puts them, which C
// does not know: one that goes out of the program says `[CRepr]`.
struct Mixed { public int8 mA; public int64 mB; }
struct Even { public int32 mA; public int32 mB; }
[CRepr] struct Meant { public int8 mA; public int64 mB; }
class Program
{
	[LinkName("strlen")] static extern int Length(Mixed* p); // warn: the fields of `Mixed` do not lie in the order
	[LinkName("strlen")] static extern int Length2(Even* p);
	[LinkName("strlen")] static extern int Length3(Meant* p, Object o);
	static int Main()
	{
		Mixed m = default; Even e = default; Meant n = default;
		return Length(&m) + Length2(&e) + Length3(&n, null);
	}
}
