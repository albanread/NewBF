// N43: a `Box<float>` is an `ITake<float>` and no `ITake<int>`; called as one,
// it went to no method at all.
using System;
using System.Collections;

interface ITake<T> { void Take(T v); }
class Box<T> : ITake<T> { public void Take(T v) { } }
class Ints : ITake<int> { public void Take(int v) { } }

class Program
{
	static void Give<T, C>(C c, T v) where C : ITake<T> { c.Take(v); }
	static void One<C>(C c) where C : ITake<int> { c.Take(1); }
	static void Sum(IEnumerator<int> e) { }

	static int Main()
	{
		ITake<int> a = scope Box<float>(); // refuse: cannot convert `Box<float>` to `ITake<int>`
		ITake<float> b = scope Ints(); // refuse: cannot convert `Ints` to `ITake<float>`
		Give(scope Ints(), 1.5f); // refuse: wants `C : ITake<T>`, which `Ints` is not
		One(scope Box<float>()); // refuse: wants `C : ITake<int>`, which `Box<float>` is not
		Sum(scope List<float>().GetEnumerator()); // refuse: to `IEnumerator<int>`
		IEnumerable<int> e = scope List<float>(); // refuse: cannot convert `List<float>` to `IEnumerable<int>`
		ITake<int> good = scope Box<int>();
		Give(scope Ints(), 1);
		return 42;
	}
}
