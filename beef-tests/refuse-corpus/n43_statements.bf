// N43: statements, loops, `switch`es and delegates that upstream refuses too.
using System;
using System.Collections;
using System.IO;

enum E { A, B }
enum P { case X(int a); case Y; }
struct S { public int x; public int y; }
class C { public int mX; public this(int x) { mX = x; } public ~this() {} public virtual int V() => 1; }
class D : C { public this() : base(1) {} public override int V() => 2; }
class Program {
static Result<int> Rs() => .Err;
static mixin Mx(int a) { a + 1 }
static mixin Mr(var a) { a++; }
static int Two() => 2;
static void Vo() {} 

	static int T0()
	{
		int a = 3; E e = .A; P pp = .X(3); S s = .(); D d = scope .(); C c = d; String t = scope .("x"); int[3] fx = .(1, 2, 3); Object ob = d; StringView sv = "abc"; int? nn = 3;
		{ switch (e) { case .A: case .C: default: } }                // refuse: `E` has no case `C`
		{ switch (e) { case .A: } }                                  // refuse: the `switch` leaves out `.B` of `E`: add the arm, or a `default`
		{ switch (pp) { case .X(let q, let r): default: } }          // refuse: the case `X` of `P` has 1 value, not 2
		{ switch (pp) { case .X(let q): case .Z: default: } }        // refuse: `P` has no case `Z`
		{ switch (pp) { case .X("a"): default: } }                   // refuse: cannot convert `String` to `int`
		{ switch (a) { case "a": default: } }                        // refuse: cannot convert `String` to `int`
		{ switch (a) { case 1: case 1: default: } }                  // refuse: the `switch` has a `case 1` already
		{ switch (t) { case 3: default: } }                          // refuse: cannot convert `int` to `String`
		{ switch (a) { case .A: default: } }                         // refuse: `int` has no `.A`
		{ if (a) {} }                                                // refuse: cannot convert `int` to `bool`
		{ if (c) {} }                                                // refuse: cannot convert `C` to `bool`
		{ if (t) {} }                                                // refuse: cannot convert `String` to `bool`
		{ if (nn) {} }                                               // refuse: cannot convert `int?` to `bool`
		{ if (a = 3) {} }                                            // refuse: cannot convert `int` to `bool`
		{ while (a) {} }                                             // refuse: cannot convert `int` to `bool`
		{ for (int i = 0; i; i++) {} }                               // refuse: cannot convert `int` to `bool`
		{ for (int q in t) {} }                                      // refuse: cannot convert `char8` to `int` without a cast
		{ for (String q in fx) {} }                                  // refuse: cannot convert `int` to `String`
		{ for (let q in 0..<"a") {} }                                // refuse: a range goes from a whole number to another, and this is a `String`
		{ for (let (q, r) in fx) {} }                                // refuse: the names in `(q, r)` want a tuple, and `int` is none
		{ Mx!("a"); }                                                // refuse: cannot convert `String` to `int`
		{ int q = Vo(); }                                            // refuse: cannot convert `void` to `int`
		{ delete a; }                                                // refuse: cannot delete a `int`: it is a value, and nothing made with `new`
		{ delete s; }                                                // refuse: cannot delete a `S`: it is a value, and nothing made with `new`
		{ delete fx; }                                               // refuse: cannot delete a `int[3]`: it is a value, and nothing made with `new`
		return 0;
	}

	static int T1()
	{
		int a = 3; E e = .A; P pp = .X(3); S s = .(); D d = scope .(); C c = d; String t = scope .("x"); int[3] fx = .(1, 2, 3); Object ob = d; StringView sv = "abc"; int? nn = 3;
		{ defer delete a; }                                          // refuse: cannot delete a `int`: it is a value, and nothing made with `new`
		{ defer { return 3; } }                                      // refuse: a `defer` cannot have a `return` in it
		{ let q = Try!(a); }                                         // refuse: `Try!` wants a `Result`, and `int` is none
		{ let q = Try!(Rs()); }                                      // refuse: `Try!` returns the error from this method, and it returns `int`: it must return a `Result`
		{ let q = Rs().Value.Foo; }                                  // refuse: `int` has no member `Foo`
		{ int q = nn; }                                              // refuse: cannot convert `int?` to `int`
		{ let q = c as D; q.mNope = 3; }                             // refuse: `D` has no member `mNope`
		{ let q = a as int; }                                        // refuse: `as int` gives `null` where it is none, and a `int` cannot be that: write `as int?`
		{ let q = c is Nope; }                                       // refuse: the type `Nope` does not exist
		{ let q = (Nope)a; }                                         // refuse: the type `Nope` does not exist
		{ let q = (int)c; }                                          // refuse: cannot cast `C` to `int`
		{ let q = (String)a; }                                       // refuse: cannot cast `int` to `String`
		{ let q = (int)t; }                                          // refuse: cannot cast `String` to `int`
		{ let q = (E)"a"; }                                          // refuse: cannot cast `String` to `E`
		{ let q = sizeof(Nope); }                                    // refuse: the type `Nope` does not exist
		{ let q = typeof(a); }                                       // refuse: the type `a` does not exist
		{ int[] q = new int[] { 1, "a" }; }                          // refuse: cannot convert `String` to `int`
		{ int[] q = scope int["a"]; }                                // refuse: cannot convert `String` to `int`
		{ int[,] q = scope int[2]; }                                 // refuse: cannot convert `int[]` to `int[,]`
		{ int[,] q = scope int[2, 2]; q[0] = 3; }                    // refuse: a `int[,]` takes 2 indices, not 1
		{ int[a] q = ?; }                                            // refuse: the size of a fixed-size array wants a constant, and `a` is none
		{ int[-1] q = ?; }                                           // refuse: an array cannot have less than no elements
		{ delegate int(int) q = (x) => "a"; }                        // refuse: cannot convert `String` to `int`
		{ delegate int(int) q = (x, y) => 3; }                       // refuse: the lambda has 2 parameters, and `delegate int(int)` has 1
		{ delegate int(int) q = (x) => { }; }                        // refuse: the method must return a `int`, and can end here without one
		return 0;
	}

	static int T2()
	{
		int a = 3; E e = .A; P pp = .X(3); S s = .(); D d = scope .(); C c = d; String t = scope .("x"); int[3] fx = .(1, 2, 3); Object ob = d; StringView sv = "abc"; int? nn = 3;
		{ delegate int(int) q = scope (x) => x; q("a"); }            // refuse: cannot convert `String` to `int`
		{ function int() q = => Vo; }                                // refuse: `Vo` is `void()`, and no `function int()`
		{ function void() q = => Two; }                              // refuse: `Two` is `int()`, and no `function void()`
		{ function int(int) q = => Two; }                            // refuse: `Two` is `int()`, and no `function int(int)`
		{ let q = => Two; }                                          // refuse: a method alone does not tell what `q` is: write it, as in `delegate void() q = => Two`
		{ let q = (x) => x; }                                        // refuse: cannot tell the type of this lambda: write it, as in `delegate int(int) q = …`
		{ a.b.c = 3; }                                               // refuse: `int` has no member `b`
		{ a..b = 3; }                                                // refuse: `int` has no member `b`
		{ t..Append("a")..Nope(); }                                  // refuse: `String` has no method `Nope`
		{ c?.mNope = 3; }                                            // refuse: `C` has no member `mNope`
		{ let q = c?.mX; int r = q; }                                // refuse: cannot convert `int?` to `int`
		{ let q = a ?? 3; }                                          // refuse: `??` cannot follow a `int`, which is never null
		{ let q = nn ?? "a"; }                                       // refuse: the two sides of `??` are `int` and `String`, and neither converts to the other
		{ let q = c ?? t; }                                          // refuse: the two sides of `??` are `C` and `String`, and neither converts to the other
		{ let q = true ? 1 : "a"; }                                  // refuse: the two sides of `?:` are `int` and `String`, and neither converts to the other
		{ let q = true ? c : t; }                                    // refuse: the two sides of `?:` are `C` and `String`, and neither converts to the other
		{ let q = !c; }                                              // refuse: cannot convert `C` to `bool`
		{ let q = ~t; }                                              // refuse: no `~` takes `String`
		{ let q = -t; }                                              // refuse: no `-` takes `String`
		{ let q = c < d; }                                           // refuse: no `<` takes `C` and `D`
		{ let q = c == s; }                                          // refuse: no `==` takes `C` and `S`
		{ let q = s == 3; }                                          // refuse: no `==` takes `S` and `int`
		{ let q = t == 3; }                                          // refuse: no `==` takes `String` and `int`
		{ let q = e == 1; }                                          // refuse: no `==` takes `E` and `int`
		{ let q = e == .C; }                                         // refuse: `E` has no case `C`
		return 0;
	}

	static int T3()
	{
		int a = 3; E e = .A; P pp = .X(3); S s = .(); D d = scope .(); C c = d; String t = scope .("x"); int[3] fx = .(1, 2, 3); Object ob = d; StringView sv = "abc"; int? nn = 3;
		{ let q = e == P.Y; }                                        // refuse: no `==` takes `E` and `P`
		{ let q = e < 1; }                                           // refuse: no `<` takes `E` and `int`
		{ let q = a && true; }                                       // refuse: cannot convert `int` to `bool`
		{ let q = t + 3; }                                           // refuse: no `+` takes `String` and `int`
		{ let q = "a" + 3; }                                         // refuse: no `+` takes `String` and `int`
		{ let q = t - t; }                                           // refuse: no `-` takes `String` and `String`
		{ let q = sv + sv; }                                         // refuse: no `+` takes `StringView` and `StringView`
		{ let q = c.V; }                                             // refuse: `C` has no field or property `V`, but a method: `c.V(…)` calls it, and `=> c.V` makes a delegate of it
		{ let q = c.V + 1; }                                         // refuse: `C` has no field or property `V`, but a method: `c.V(…)` calls it, and `=> c.V` makes a delegate of it
		{ c.V = 3; }                                                 // refuse: `C` has no field or property `V`, but a method: `c.V(…)` calls it, and `=> c.V` makes a delegate of it
		{ let q = **a; }                                             // refuse: `a` is `int`, and no pointer
		{ let q = &a; q.x = 3; }                                     // refuse: `int` has no member `x`
		{ let q = &a; int r = q; }                                   // refuse: cannot convert `int*` to `int`
		{ let q = &a; int* r = q + 1; r = q + "a"; }                 // refuse: no `+` takes `int*` and `String`
		{ let q = &s; q.z = 3; }                                     // refuse: `S` has no member `z`
		{ break; }                                                   // refuse: `break` has no loop around it to leave
		{ continue; }                                                // refuse: `continue` has no loop around it to leave
		{ return "a"; }                                              // refuse: cannot convert `String` to `int`
		{ return; }                                                  // refuse: `return` needs a value of type `int`
		return 0;
	}

	public static void Main() { }
}
