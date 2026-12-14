// N43: names in two namespaces, statements that do nothing, methods given as
// delegates of another shape.
using System;
using System.Collections;
using One;
using Two;

namespace One { class Item { public static int F() => 1; } class Grid<T> {} }
namespace Two { class Item { public static int F() => 2; } class Grid<T> {} }
namespace Three { class Lone {} class Pair {} }
namespace Four { class Pair {} }

enum E { A, B }
class P { public int a; public void M(int a) {} public int N() => 1; public int this[int i] => i; }

class Program {
static void F(int a) {}
static void V() {}
static int Gt<T>(T a) => 5;

	static int T0()
	{
		int a = 3; P p = scope .(); bool b = true; int[3] ar = .(1, 2, 3);
		{ Item x = null; }                                           // refuse: `Item` is `One.Item` or `Two.Item`
		{ let x = scope Grid<int>(); }                               // refuse: `Grid` is `One.Grid` or `Two.Grid`
		{ Item.F(); }                                                // refuse: `Item` is `One.Item` or `Two.Item`
		{ Object o = null; b = o is Item; }                          // refuse: `Item` is `One.Item` or `Two.Item`
		{ Pair x = null; }                                           // refuse: the type `Pair` is in the namespace `Three`, and another in `Four`
		{ Lone x = null; }                                           // refuse: the type `Lone` is in the namespace `Three`
		{ a; }                                                       // refuse: `a` does nothing here
		{ p.a; }                                                     // refuse: `p.a` does nothing here
		{ a == 3; }                                                  // refuse: `a == 3` does nothing here
		{ a + 1; }                                                   // refuse: `a + 1` does nothing here
		{ 3; }                                                       // refuse: `3` does nothing here
		{ "text"; }                                                  // refuse: does nothing here
		{ -a; }                                                      // refuse: `-a` does nothing here
		{ !b; }                                                      // refuse: `!b` does nothing here
		{ p[1]; }                                                    // refuse: `p[1]` does nothing here
		{ b ? a : 2; }                                               // refuse: does nothing here
		{ E.A; }                                                     // refuse: `E.A` does nothing here
		{ const int c; }                                             // refuse: `const c` needs its value here
		{ delegate void() d = scope => F; }                          // refuse: `F` is `void(int)`, and no `delegate void()`
		{ delegate void() d = scope => p.M; }                        // refuse: `p.M` is `void(int)`, and no `delegate void()`
		{ delegate void(int) d = scope => p.N; }                     // refuse: `p.N` is `int()`, and no `delegate void(int)`
		{ delegate int() d = scope => V; }                           // refuse: `V` is `void()`, and no `delegate int()`
		{ int[] x = int[](1, 2); }                                   // refuse: cannot convert `int[2]` to `int[]`
		{ int[] x = .(1, 2); }                                       // refuse: `int[]` is an array, so it is made with `new` or `scope`
		{ String x = .("a"); }                                       // refuse: `String` is a class, so it is made with `new` or `scope`
		{ delegate int(int, int) d = scope => Gt; }                  // refuse: write its types, as in `Gt<int>`
		{ Object o = null; let x = o as Three.Nope; }                // refuse: the type `Nope` does not exist
		return a;
	}
static int Main() => T0();
}
