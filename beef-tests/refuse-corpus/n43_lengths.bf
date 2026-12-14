// N43: the length of an array that is not known before the program runs, and
// an array or a pointer as an `Object`.
using System;

class Program
{
	static int Ask() { Console.Write("how many?"); return 3; }

	static int Main()
	{
		int[Ask()] a = ?; // refuse: the size of a fixed-size array: NewBF cannot work out what `Ask()` is
		int n = 3;
		int[n] b = ?; // refuse: the size of a fixed-size array wants a constant, and `n` is none
		int[] c = scope .(1, 2);
		Object o = (Object)c; // refuse: NewBF cannot box a pointer or an array into an `Object`
		return 42;
	}
}
