// expect: 42
// N42: a sum of ninety terms, and fifty blocks in each other: they filled the
// two megabytes of a thread's stack.
using System;

class Program
{
	static int F(int a, int b) => a * b;

	static int Main()
	{
		int a = 2;
		int sum = F(a, 0) + F(a, 1) + F(a, 2) + F(a, 3) + F(a, 4) + F(a, 5) + F(a, 6) + F(a, 0) + F(a, 1) + F(a, 2) + F(a, 3) + F(a, 4) + F(a, 5) + F(a, 6) + F(a, 0) + F(a, 1) + F(a, 2) + F(a, 3) + F(a, 4) + F(a, 5) + F(a, 6) + F(a, 0) + F(a, 1) + F(a, 2) + F(a, 3) + F(a, 4) + F(a, 5) + F(a, 6) + F(a, 0) + F(a, 1) + F(a, 2) + F(a, 3) + F(a, 4) + F(a, 5) + F(a, 6) + F(a, 0) + F(a, 1) + F(a, 2) + F(a, 3) + F(a, 4) + F(a, 5) + F(a, 6) + F(a, 0) + F(a, 1) + F(a, 2) + F(a, 3) + F(a, 4) + F(a, 5) + F(a, 6) + F(a, 0) + F(a, 1) + F(a, 2) + F(a, 3) + F(a, 4) + F(a, 5) + F(a, 6) + F(a, 0) + F(a, 1) + F(a, 2) + F(a, 3) + F(a, 4) + F(a, 5) + F(a, 6) + F(a, 0) + F(a, 1) + F(a, 2) + F(a, 3) + F(a, 4) + F(a, 5) + F(a, 6) + F(a, 0) + F(a, 1) + F(a, 2) + F(a, 3) + F(a, 4) + F(a, 5) + F(a, 6) + F(a, 0) + F(a, 1) + F(a, 2) + F(a, 3) + F(a, 4) + F(a, 5) + F(a, 6) + F(a, 0) + F(a, 1) + F(a, 2) + F(a, 3) + F(a, 4) + F(a, 5);
		int deep = 0;
		if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { if (a > 1) { deep++; } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } } }
		return sum == 534 && deep == 1 ? 42 : 1;
	}
}
