using System;

// N40: a `function` is a code address, a delegate an object.
class B { public function int(int) mA; public delegate int(int) mD; }
class Program
{
	static void Take(function int(int) f) {}
	static int Main()
	{
		let b = scope B();
		int k = 3;
		b.mA = (n) => n + k; // refuse: cannot capture `k`
		delegate int(int) d = scope (n) => n;
		b.mA = d; // refuse: cannot convert `delegate int(int)` to `function int(int)`
		Take(d); // refuse: cannot convert
		function int(int) f = (n) => n;
		b.mD = f; // refuse: cannot convert `function int(int)` to `delegate int(int)`
		return b.mA(1);
	}
}
