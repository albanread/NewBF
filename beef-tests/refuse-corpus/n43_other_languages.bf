// N43: statements that other languages have, and what Beef has instead.
using System;

class Program
{
	static bool[8, 12] sMap;                                   // refuse: an array of a fixed size has one size
	static int Main()
	{
		int a = 1;
		throw new Exception("a");                          // refuse: Beef has no exceptions: return a `Result<T>`
		try { a = 2; } catch (Exception e) { } finally { } // refuse: Beef has no exceptions, so no `try`
		goto done;                                         // refuse: Beef has no `goto`
		foreach (var x in xs) a++;                         // refuse: Beef writes `for (let x in xs)`
		foreach (int x in xs) { a++; }                     // refuse: Beef writes `for (let x in xs)`
		lock (a) { a++; }                                  // refuse: Beef has no `lock`
		int[] b = {1, 2};                                  // refuse: an array's values are written `scope .(1, 2)`
		int[] c = [1, 2];                                  // refuse: an array's values are written `scope .(1, 2)`
		int d[3];                                          // refuse: the size of an array goes with the type
		int f[] = {1, 2};                                  // refuse: the size of an array goes with the type
		return a;
	}
}
