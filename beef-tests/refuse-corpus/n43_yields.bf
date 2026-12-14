// N43: `yield` where no `List<T>` is returned (an `IEnumerator<int>` stopped
// the program), and of what is no `T`.
using System;
using System.Collections;

class Program
{
	static IEnumerator<int> One(int n)
	{
		for (int i < n)
			yield return i; // refuse: `yield` gives the elements of a `List<T>`, and this method returns a `IEnumerator<int>`
	}
	static void Two()
	{
		yield return 1; // refuse: `yield` gives the elements of a `List<T>`, and this method returns nothing
	}
	static List<int> Three()
	{
		yield return "a"; // refuse: cannot convert `String` to `int`
	}
	static int Main()
	{
		delegate void() f = scope () => { yield break; }; // refuse: `yield` gives the elements of the `List<T>` that its method returns, and this one returns none
		return 42;
	}
}
