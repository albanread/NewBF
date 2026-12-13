// N42: a method that is named and not called has no value.
using System;

class X
{
	public int Two(int a, int b) => a + b;
	public static int Three() => 3;

	int Own()
	{
		return Three; // refuse: `X` has no field or property `Three`, but a method
	}
}

class Program
{
	static void Take(int a) { }

	static int Main()
	{
		X x = scope .();
		delegate int() f = scope () => x.Two; // refuse: `X` has no field or property `Two`, but a method: `x.Two(…)` calls it, and `=> x.Two` makes a delegate of it
		let n = x.Two; // refuse: but a method: `x.Two(…)` calls it
		if (X.Three == 3) // refuse: but a method: `X.Three(…)` calls it
			return 1;
		int m = X.Three + 1; // refuse: but a method
		Take(X.Three); // refuse: but a method
		delegate int(int, int) g = scope => x.Two;
		function int() h = => X.Three;
		return g(1, 2) + h();
	}
}
