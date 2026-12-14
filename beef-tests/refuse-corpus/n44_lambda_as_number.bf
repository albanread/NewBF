// N44: a lambda where a number, an enum or an array is wanted gave its address,
// and one with other parameters took the place of none that fits.
using System;

enum Mode { A, B }
class Box { public this(Mode m) { } }
class Two { public this(Mode m) { } public this(delegate void(int) d) { delete d; } }

class Program
{
	static void One(Mode m) { }
	static void F(int a) { }
	static void F(delegate void(int) d) { }

	static int Main()
	{
		int n = scope () => { }; // refuse: a lambda cannot be a `int`
		int[] a = scope () => { }; // refuse: a lambda cannot be a `int[]`
		One(scope () => { }); // refuse: a lambda cannot be a `Mode`
		let b = scope Box(scope () => { }); // refuse: a lambda cannot be a `Mode`
		let c = scope Two(scope () => { }); // refuse: no `Two` takes (a lambda with 0 parameters)
		F(scope () => { }); // refuse: no `F` takes (a lambda with 0 parameters)
		F(scope (x) => { });
		let l = scope Lazy<String>(scope () => "v"); // refuse: no `Lazy` takes (a lambda with 0 parameters)
		return n + a.Count;
	}
}
