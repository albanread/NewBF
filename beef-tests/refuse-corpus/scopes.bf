using System;

// N42: scopes that are not there, and what a mixin cannot give the room for.
class Program
{
	static mixin M() { scope:mixin String("m") }
	public static int Main()
	{
		let a = scope:mixin String("a"); // refuse: this is no mixin
		defer:mixin Console.Write("b"); // refuse: this is no mixin
		let c = scope:Outer String("c"); // refuse: nothing around it is
		defer:Outer Console.Write("d"); // refuse: nothing around it is
		let e = M!:Outer(); // refuse: nothing around it is labeled `Outer`
		let f = new:Nowhere! String("f"); // refuse: the name `Nowhere` does not exist
		int[] g = new:ScopedAlloc! int[4]; // refuse: cannot make an array through a mixin
		return a.Length + c.Length + e.Length + f.Length + g.Count;
	}
}
