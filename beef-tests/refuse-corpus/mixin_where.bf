// N42: what a mixin asks of its type parameter.
using System;

class Program
{
	static mixin Free<T>(T a) where T : class { }

	static int Main()
	{
		Free!("a");
		Free!(3); // refuse: `Free` wants `T : class`, which `int` is not
		return 0;
	}
}
