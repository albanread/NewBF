// N43: generic methods and types that need a longer one of themselves.
using System;
using System.Collections;

class Deep<T> { public static void F(int n) { if (n > 0) Deep<List<T>>.F(n - 1); } }   // refuse: `Deep` has no end

class Program
{
	static void R<T>(int n) { if (n > 0) R<List<T>>(n - 1); }   // refuse: `R` has no end
	static void Main()
	{
		R<int>(3);
		Deep<int>.F(3);
		for (int i < 3)
		{
			defer { break; }                        // refuse: a `defer` cannot have a `break` in it
		}
	}
}
