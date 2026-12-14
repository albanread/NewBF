// N43, N44: what cannot go into a C function's `...`, and one that is not C's.
using System;

class Program {
	[CLink] static extern int32 sprintf(char8* to, char8* format, ...);
	static int Sum(int n, ...) { return n; }

	static void Main() {
		char8[40] b = ?;
		StringView text = "a";
		sprintf(&b, "%d", 5);
		sprintf(&b, "%s", text); // refuse: a `StringView` cannot go into the `...` of `sprintf`
		sprintf(&b, "%d", (1, 2)); // refuse: cannot go into the `...` of `sprintf`
		sprintf(&b); // refuse: `sprintf` takes 2 or more arguments, not 1
		Console.WriteLine(Sum(1, 2)); // refuse: `Sum` takes `...`, which NewBF can call only where it is a C function
	}
}
