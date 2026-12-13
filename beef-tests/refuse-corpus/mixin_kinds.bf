// N42: mixins.
using System;

class Program
{
	static mixin Own(int n)
	{
		int r = 1;
		if (n > 0)
			r += Own!(n - 1); // refuse: the mixin `Own` is written out where it is used, and here that is in itself
		r
	}
	static mixin Free<T>(T a) where T : class { delete a; }
	static mixin Put(var a) { a = 3; }

	static int Main()
	{
		int b = Own!(3);
		Put!(var c); // refuse: the type of `c` is not told here: write it before the name
		return b;
	}
}
