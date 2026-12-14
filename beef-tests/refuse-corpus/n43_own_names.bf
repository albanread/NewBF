// N43: the program's own types that are named like the corlib's are checked
// as its other types are.
using System;

class Pool { public int mA = 3; public int Go(int n) => n + 1; }
class Math { public static int Sqrt(int a) => a + 1; }
class Path { public int mN; public this(int n) { mN = n; } }
struct Span { public int mN; }
struct Handle { public int N { get => 3; set mut { } } }
enum Type { case A, B; }

class Program
{
	static Handle Find() => .();
	static int Main()
	{
		{ Pool p = scope .(); p.Nope(); }                                // refuse: `Pool` has no method `Nope`
		{ Pool p = scope .(); p.Go("a"); }                               // refuse: cannot convert `String` to `int`
		{ Pool p = scope .(); int q = p.mB; }                            // refuse: `Pool` has no member `mB`
		{ Math.Nope(3); }                                                // refuse: `Math` has no method `Nope`
		{ Path p = scope .(); }                                          // refuse: `Path` has no constructor without arguments
		{ Type t = .C; }                                                 // refuse: `Type` has no case `C`
		{ Span s = .(); s.mX = 3; }                                      // refuse: `Span` has no member `mX`
		{ let h = Find(); h.N = 3; }                                     // refuse: cannot change `h`: it is a `let`
		{ int q = Math.Sqrt(3) + scope Pool().Go(1); }
		return 0;
	}
}
