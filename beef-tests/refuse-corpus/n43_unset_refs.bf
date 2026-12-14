// N43: what is written through an object, a pointer or an array needs the
// variable to have its value first, and a lambda copies what it reads.
using System;

class Node { public int mV; public int P { get; set; } public int[2] mA; }

class Program
{
	static void Fill(out Node n)
	{
		n.mV = 3; // refuse: `n` is read before it has a value
		n = null;
	}

	static int Main()
	{
		Node a;
		a.mV = 1; // refuse: `a` is read before it has a value
		Node b;
		b.P = 1; // refuse: `b` is read before it has a value
		Node c;
		c.mA[0] = 1; // refuse: `c` is read before it has a value
		int[] d;
		d[0] = 1; // refuse: `d` is read before it has a value
		int* e;
		e[0] = 1; // refuse: `e` is read before it has a value
		int f;
		delegate int() g = scope () => f; // refuse: `f` is read before it has a value
		return 42;
	}
}
