// N43: a struct that a method returns as an interface is boxed for that method
// only: what came back was gone (a `for` over it did nothing).
using System;
using System.Collections;

interface IShape { int Sides(); }
struct Point { public int mX; }
enum Kind : IShape { A, B; public int Sides() => 2; }
struct Square : IShape { public int Sides() => 4; }

class Program
{
	static IEnumerator<int> Each(List<int> l) => l.GetEnumerator(); // refuse: `new box` gives one that can
	static IShape Make() { return Square(); } // refuse: the value is boxed for this method only
	static IShape Kept() { return new box Square(); }
	static Object Number() => 5; // refuse: cannot be returned as an object or an interface

	static int Main()
	{
		IShape a = scope box Square();
		IShape b = scope box 5; // refuse: cannot convert `int` to `IShape`
		IShape c = scope box Point(); // refuse: cannot convert `Point` to `IShape`
		IShape d = scope box Kind.A; // refuse: `Kind` cannot be boxed as `IShape` in NewBF yet
		return 42;
	}
}
