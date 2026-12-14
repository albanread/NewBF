// N43: a generic's `T` that is an array, put in an `Object` (it was shown as a
// delegate).
using System;

class Program
{
	static void Show<T>(T t)
	{
		Object o = t; // refuse: NewBF cannot box a pointer or an array into an `Object`
		Console.Write(o);
	}

	static int Main()
	{
		Show(4);
		Show(scope int[](1, 2));
		return 42;
	}
}
