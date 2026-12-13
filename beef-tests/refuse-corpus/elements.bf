using System;

// N42: as many elements as the array has, or `?` (or a comma) at the end for
// the rest. More of them wrote past the array.
class Program
{
	public static int Main()
	{
		int[] a = scope int[2](1, 2, 3); // refuse: too many elements, 1 more than the array has
		int[] b = scope int[4](1, 2); // refuse: too few elements, 2 more are expected
		int[] c = scope int[4](1, 2, ?);
		int[] d = scope int[4](1, 2, );
		int* e = scope int[2]*(1, 2, 3); // refuse: too many elements, 1 more than there is room for
		int* f = scope int[4]*(1, 2); // refuse: too few elements, 2 more are expected
		int* g = scope int[4]*(1, 2, ?);
		return a.Count + b.Count + c.Count + d.Count + *e + *f + *g;
	}
}
