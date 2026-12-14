// N43: names of other languages, names but for a capital letter, and operators
// that took a text's address for a number.
using System;

class Foo { public int mCount; public void Run() {} }

class Program
{
	static int Main()
	{
		{ string s = "a"; }                                // refuse: the type `string` does not exist: is it `String`?
		{ byte b = 1; }                                    // refuse: is it `uint8`?
		{ foo f = null; }                                  // refuse: the type `foo` does not exist: is it `Foo`?
		let f = scope Foo();
		f.mcount = 1;                                      // refuse: `Foo` has no member `mcount`: is it `mCount`?
		f.run();                                           // refuse: `Foo` has no method `run`: is it `Run`?
		Console.Writeline("a");                            // refuse: is it `WriteLine`?
		int? n = 1; float r = 1; char8 c = 'a';
		{ let q = 'a' + "b"; }                             // refuse: no `+` takes `char8` and `String`
		{ let q = n + "a"; }                               // refuse: no `+` takes `int?` and `String`
		{ let q = r & 2; }                                 // refuse: no `&` takes `float` and `int`
		{ let q = 1 << r; }                                // refuse: no `<<` takes `int` and `float`
		{ let q = c * 2; }                                 // refuse: no `*` takes `char8` and `int`
		return 0;
	}
}
