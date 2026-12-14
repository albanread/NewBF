using System;

// N46: Compiler.Assert of what is plainly not so.
class Program
{
	enum Mode { A, B }
	const int cN = 5;
	static void Take(String s) { }
	static int Main()
	{
		Compiler.Assert(cN == 5);
		Compiler.Assert(cN == 6); // refuse: Assert failed
		Compiler.Assert(sizeof(int) == 4, "int is wide"); // refuse: int is wide
		int n = 1;
		Take(n + Mode.B); // refuse: cannot convert `Program.Mode` to `String`
		for (let (a, (b, c)) in scope int[2]) { } // refuse: want a tuple, and `int` is none
		return 0;
	}
}
