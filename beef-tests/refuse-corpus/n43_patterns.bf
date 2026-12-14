// N43: patterns, generics, local functions and the library, called wrongly.
using System;
using System.Collections;
using System.IO;

enum P { case X(int a, int b); case Y; }
class A { public int mA; public virtual void V() {} public abstract void W(); }
class B : A { public override void V() {} public override void W() {} public void Only() {} protected int mP; }
class G<T> { public T mT; public void Set(T t) { mT = t; } public
static T sT; }
class Program {
static mixin Grow(var v) { v += 1; }
static mixin Pair(int a, int b) { a + b }
static mixin Rets(int a) { if (a > 3) return 5; a }
static int Add(int a, int b = 2) => a + b;
static void F(StringView s) {}
static int[] sA;
static int this[int i] => i;

	static int T0()
	{
		int a = 3; B b = scope .(); A ab = b; G<int> g = scope .(); P p = .X(1, 2); String s = scope .("abc"); List<int> l = scope .(); int[] ar = scope .(3, 1, 2);
		{ Pair!(1, "a"); }                                           // refuse: cannot convert `String` to `int`
		{ let q = Pair!("a", "b"); }                                 // refuse: cannot convert `String` to `int`
		{ ab.Only(); }                                               // refuse: `A` has no method `Only`
		{ ab.mP = 3; }                                               // refuse: `A` has no member `mP`
		{ b.mP = 3; }                                                // refuse: `B.mP` is protected
		{ g.mT = "a"; }                                              // refuse: cannot convert `String` to `int`
		{ g.Set("a"); }                                              // refuse: cannot convert `String` to `int`
		{ G<int>.sT = "a"; }                                         // refuse: cannot convert `String` to `int`
		{ G.sT = 3; }                                                // refuse: `G` takes 1 type argument, not none
		{ G<String>.sT = 3; }                                        // refuse: cannot convert `int` to `String`
		{ G<int, int> q = null; }                                    // refuse: `G` takes 1 type argument, not 2
		{ G q = null; }                                              // refuse: `G` takes 1 type argument, not none
		{ G<int> q = scope G<String>(); }                            // refuse: cannot convert `G<String>` to `G<int>` without a cast
		{ G<int> q = scope G(); }                                    // refuse: `G` takes 1 type argument, not none
		{ if (p case .X(let x)) {} }                                 // refuse: the case `X` of `P` has 2 values, not 1
		{ if (p case .X(let x, let y, let z)) {} }                   // refuse: the case `X` of `P` has 2 values, not 3
		{ if (p case .X(_, let y)) { y.Foo(); } }                    // refuse: `Int64` has no method `Foo`
		{ if (p case .X(1, "a")) {} }                                // refuse: cannot convert `String` to `int`
		{ if (p case P.Z) {} }                                       // refuse: `P` has no case `Z`
		{ if (p == .X) {} }                                          // refuse: the case `X` of `P` has values: write them, `.X(…)`
		{ let x = p.X; }                                             // refuse: `X` is a case of `P`: write `P.X`
		{ let x = p.a; }                                             // refuse: `P` has no member `a`
		{ p = .X; }                                                  // refuse: the case `X` of `P` has values: write them, `.X(…)`
		{ p = .X(1); }                                               // refuse: the case `X` of `P` has 2 values, not 1
		{ switch (a) { case 1: continue; default: } }                // refuse: `continue` has no loop around it to leave
		return 0;
	}

	static int T1()
	{
		int a = 3; B b = scope .(); A ab = b; G<int> g = scope .(); P p = .X(1, 2); String s = scope .("abc"); List<int> l = scope .(); int[] ar = scope .(3, 1, 2);
		{ for (let i in 0..<3) { i = 3; } }                          // refuse: cannot change `i`: it is a `let`, or a constant
		{ for (let x in l) { l.Add(x); x.Foo(); } }                  // refuse: `Int64` has no method `Foo`
		{ for (let x in l) x = 3; }                                  // refuse: cannot change `x`: it is a `let`, or a constant
		{ for (let (x, y) in l) {} }                                 // refuse: the names in `(x, y)` want a tuple, and `int` is none
		{ delegate void() q = scope () => { return 3; }; }           // refuse: there is nothing to return here: what this is in gives `void`
		{ delegate int() q = scope () => { if (a > 3) return 3; }; } // refuse: the method must return a `int`, and can end here without one
		{ delegate int() q = scope () => { return "a"; }; }          // refuse: cannot convert `String` to `int`
		{ delegate int() q = scope () => { nope; return 1; }; }      // refuse: the name `nope` does not exist in the current context
		{ delegate int(String) q = scope (x) => x; }                 // refuse: cannot convert `String` to `int`
		{ delegate int(ref int) q = scope (x) => x; q(a); }          // refuse: `q` takes this by `ref` or `out`: write the word before it
		{ Func<int> q = scope () => "a"; }                           // refuse: cannot convert `String` to `int`
		{ Func<int, int> q = scope (x) => x; String r = q(1); }      // refuse: cannot convert `int` to `String`
		{ Event<Action> q = default; q.Add(3); }                     // refuse: cannot convert `int` to `delegate void()`
		{ int Loc(int x) => x; Loc("a"); }                           // refuse: cannot convert `String` to `int`
		{ int Loc(int x) { } Loc(1); }                               // refuse: the method must return a `int`, and can end here without one
		{ int Loc(int x) => x; Loc(); }                              // refuse: `Loc` takes 1 argument, not none
		{ int Loc(int x) => y; Loc(1); }                             // refuse: the name `y` does not exist in the current context
		{ l.Sort((x) => 3); }                                        // refuse: the lambda has 1 parameter, and `delegate int(int, int)` has 2
		{ l.Sort(3); }                                               // refuse: cannot convert `int` to `delegate int(int, int)`
		{ l.RemoveAll(scope (x) => x); }                             // refuse: cannot convert `int` to `bool`
		{ l.Contains("a"); }                                         // refuse: cannot convert `String` to `int`
		{ l.IndexOf("a"); }                                          // refuse: cannot convert `String` to `int`
		{ l.AddRange("a"); }                                         // refuse: no `AddRange` takes (String)
		{ l.Insert("a", 3); }                                        // refuse: no `Insert` takes (String, int)
		{ l.RemoveAt("a"); }                                         // refuse: cannot convert `String` to `int`
		return 0;
	}

	static int T2()
	{
		int a = 3; B b = scope .(); A ab = b; G<int> g = scope .(); P p = .X(1, 2); String s = scope .("abc"); List<int> l = scope .(); int[] ar = scope .(3, 1, 2);
		{ l.ForEach((x) => {}); }                                    // refuse: `List<int>` has no method `ForEach`
		{ let q = l.Back.Foo; }                                      // refuse: `int` has no member `Foo`
		{ s.Contains(3); }                                           // refuse: no `Contains` takes (int)
		{ s.Split(3); }                                              // refuse: no `Split` takes (int)
		{ s.Replace('a'); }                                          // refuse: `Replace` takes 2 arguments, not 1
		{ s.Replace(1, 2); }                                         // refuse: no `Replace` takes (int, int)
		{ s.ToUpper(3); }                                            // refuse: `ToUpper` takes no arguments, not 1
		{ s.Length = "a"; }                                          // refuse: cannot convert `String` to `int`
		{ s[0] = "a"; }                                              // refuse: cannot convert `String` to `char8`
		{ s += 3; }                                                  // refuse: `+=` does not take a `int`: `String` has no such operator
		{ int q = int.Parse("3").Value + "a"; }                      // refuse: no `+` takes `int64` and `String`
		{ Math.Max(1, "a"); }                                        // refuse: no `Max` takes (int, String)
		{ Math.Max("a", "b"); }                                      // refuse: no `Max` takes (String, String)
		{ Math.Nope(1); }                                            // refuse: `Math` has no method `Nope`
		{ Math.Sqrt("a"); }                                          // refuse: no `Sqrt` takes (String)
		{ let q = Math.PI + "a"; }                                   // refuse: `Math` has no member `PI`
		{ File.ReadAllText(3); }                                     // refuse: `ReadAllText` takes 2 or 3 arguments, not 1
		{ let q = File.ReadAllText("a", s); int r = q; }             // refuse: cannot convert `Result<void, FileError>` to `int`
		{ DateTime q = 3; }                                          // refuse: cannot convert `int` to `DateTime`
		{ let q = DateTime.Now.Foo; }                                // refuse: `DateTime` has no member `Foo`
		{ Random q = scope .("a"); }                                 // refuse: cannot convert `String` to `int`
		return 0;
	}

	public static void Main() { }
}
