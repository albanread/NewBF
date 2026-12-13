// N42: which of two a `T` goes to, where one takes arrays.
using System;

class Program
{
	static int Of<T>(T x) => 0;
	static int Of<T>(T[] x) => 1;
	static int All<T>(T v) => Of(v); // refuse: which `Of` is meant here depends on what `T` is

	static int Main()
	{
		return All(3) + All(scope int[](1));
	}
}
