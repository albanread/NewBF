// N45: constructors of an enum, tuples in tuples, and constants that are none.
using System;

enum Shape
{
	case Circle(int r);
	public this(int r) { this = .Circle(r); }
	private this(int r, int s) { this = .Circle(r * s); }
}

enum Plain { case A, B; }

class Program
{
	static int Half<N>(N n) where N : const int => N / 2;

	static Result<(int, int)> Pair() { return (1, "ab"); } // refuse: cannot convert `String` to `int`
	static (int, int)? Maybe() { return (1, "ab"); } // refuse: cannot convert `String` to `int`

	static int Main()
	{
		Shape a = .("s"); // refuse: cannot convert `String` to `int`
		Shape b = Shape(1, 2, 3); // refuse: takes
		Shape c = Shape(1, 2); // refuse: is private
		let (d, (e, f, g)) = (1, (2, 3)); // refuse: names 3 values, and the tuple has 2
		let (h, (i, j)) = (1, 2); // refuse: want a tuple, and `int` is none
		int[2][2] k = .((1, 2), ("a", )); // refuse: cannot convert `String` to `int`
		int[3] l = (1, 2); // refuse: too few elements, 1 more are expected
		int n = 4;
		return Half(n); // refuse: wants a constant for `N`, and `n` is none
	}
}
