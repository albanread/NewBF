using System;

// N42: as many elements as the array has, or `?` (or a comma) at the end for
// the rest. More of them wrote past the array.
class Program
{
	static int[3] sField = .(1, 2); // refuse: too few elements, 1 more are expected
	const int[3] cField = .(1, 2, ?);
	static void Take(int[3] a) { }

	public static int Main()
	{
		int[] a = scope int[2](1, 2, 3); // refuse: too many elements, 1 more than the array has
		int[] b = scope int[4](1, 2); // refuse: too few elements, 2 more are expected
		int[] c = scope int[4](1, 2, ?);
		int[] d = scope int[4](1, 2, );
		int* e = scope int[2]*(1, 2, 3); // refuse: too many elements, 1 more than there is room for
		int* f = scope int[4]*(1, 2); // refuse: too few elements, 2 more are expected
		int* g = scope int[4]*(1, 2, ?);
		// N43: and those of a fixed-size array, wherever one is wanted.
		int[4] h = .(1, 2, 3); // refuse: too few elements, 1 more are expected
		int[2] i = .(1, 2, 3); // refuse: too many elements, 1 more than the array has
		int[4] j = .(1, 2, ); int[4] k = .(1, 2, ?); int[4] l = .(); int[3] m = .(1, 2, /* the rest */);
		int[2][3] n = .((1, 2), (3, 4, 5)); // refuse: too few elements, 1 more are expected
		var o = int[4](1, 2); // refuse: too few elements, 2 more are expected
		h = .(1, 2); // refuse: too few elements, 2 more are expected
		Take(.(1, 2)); // refuse: too few elements, 1 more are expected
		return a.Count + b.Count + c.Count + d.Count + *e + *f + *g;
	}
}
