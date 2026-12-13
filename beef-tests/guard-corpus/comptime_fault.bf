// guard: a [Comptime] method that stops with a fault is an error where it is
// called, not a crash of the compiler. Each test's program is this file with
// one call for `Good(1)`. N41.
using System;

class Program {
	[Comptime] static int Good(int n) { return n + 1; }
	[Comptime] static int Fatal(int n) { if (n > 2) { Runtime.FatalError("too big"); } return n; }
	[Comptime] static int Null(int n) { int* p = null; return *p + n; }
	[Comptime] static int Divide(int n) { return 10 / n; }
	[Comptime] static int Deep(int n) { return Deep(n + 1) + 1; }

	public static int32 Main() {
		int n = Good(1);
		return (int32)n;
	}
}
