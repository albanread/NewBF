// N43: a name that is not there is said where it is written.
using System;
using System.Collections;

class Two<A, B> { public static int sCount; public static int F() => 1; }
struct S { public int x; }
struct K { public int x; }
interface I { int Bump(); }
class Quiet : I { private int Bump() => 1; }       // refuse: Bump
class Wrong : I { public void Bump() { } }         // refuse: Bump

class Program
{
	int mA;
	static void F(int a) { }

	static void Types()
	{
		Two<int, int>.sCount = 3;
		Nothing<int, int>.sCount = 1;             // refuse: `Nothing
		let a = Nothing<int, int>.sCount;         // refuse: `Nothing
		Two<int>.sCount = 2;                      // refuse: `Two` takes 2 type arguments, not 1
		let b = Two<int, int>.sNope;              // refuse: has no member `sNope`
		let c = scope List<Nope>();               // refuse: `Nope`
		let d = new Nope[3];                      // refuse: `Nope`
	}

	static void Members()
	{
		S s = .();
		int a = 3;
		a.x = 4;                                  // refuse: `int` has no member `x`
		let b = s.y;                              // refuse: `S` has no member `y`
		let c = s[0];                             // refuse: `S` has no indexer
		let d = s + s;                            // refuse: no `+` takes `S` and `S`
		let e = -s;                               // refuse: no `-`
		let f = *a;                               // refuse: a
		mA = 3;                                   // refuse: the field `mA` is not `static`
		nope!(1);                                 // refuse: the name `nope` does not exist as a mixin's
		F(1) = 4;                                 // refuse: cannot assign to `F(1)`
	}

	static void Keys()
	{
		let a = scope Dictionary<K, int>();       // refuse: wants `TKey : IHashable`, which `K` is not
		let b = scope HashSet<(int, int)>();      // refuse: wants `T : IHashable`, which `(int, int)` is not
		let c = scope Dictionary<int[], int>();
	}

	public static void Main() { }
}
