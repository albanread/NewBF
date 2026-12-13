using System;

// N42: a lambda that more than one overload could take, and one that none can.
class Program
{
	static void F(delegate void(int) f) { f(1); }
	static void F(delegate void(float) f) { f(2); }
	static int G(delegate int(int) f) => f(1);
	static int G(delegate int(String) f) => f("a");
	static int Main()
	{
		F(scope (x) => { Console.WriteLine(x); }); // refuse: ambiguous: this lambda may be a `delegate void(int)` or a `delegate void(float)`
		F((delegate void(float))(scope (x) => { Console.WriteLine(x); }));
		return G(scope (x) => x.Nothing); // refuse: `int` has no member `Nothing`
	}
}
