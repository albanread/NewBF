// N44: what only an interface has a body for, or what is written `I.F`, is
// asked of the interface, or where a constraint says it.
using System;

interface I { void Hi() { Console.WriteLine("hi"); } int Size => 4; static int Make() => 4; int Own(); }
class C : I { public int Own() => 1; public void G() { Hi(); } } // refuse: the name `Hi` does not exist
class B : C { }
struct S : I { int I.Own() => 2; public int G() => Own(); } // refuse: `S` has no `Own` of its own: it is `I`'s

class Program {
	static void Main() {
		let c = scope C();
		c.Hi(); // refuse: `C` has no `Hi` of its own
		scope B().Hi(); // refuse: `B` has no `Hi` of its own
		Console.WriteLine(c.Size); // refuse: `C` has no `Size` of its own
		Console.WriteLine(C.Make()); // refuse: `C` has no `Make` of its own
		S s = default;
		Console.WriteLine(s.Own()); // refuse: `S` has no `Own` of its own
		s.Hi(); // refuse: `S` has no `Hi` of its own
	}
}

interface ISized { int Size(); }
enum En { A, B }
static class Numbers {
	static int Of(ISized i) => i.Size();
	static void Go() {
		IEquatable<int> a = 5; // refuse: cannot convert `int` to `IEquatable<int>`
		IEquatable<float> b = 5.0; // refuse: cannot convert `double` to `IEquatable<float>`
		ISized c = 5; // refuse: cannot convert `int` to `ISized`
		ISized d = En.B; // refuse: cannot convert `En` to `ISized`
		Of('a'); // refuse: cannot convert `char8` to `ISized`
		Of(En.A); // refuse: cannot convert `En` to `ISized`
	}
}
