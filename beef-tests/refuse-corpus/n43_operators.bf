// N43: calls, operators and numbers that upstream refuses too.
using System;
using System.Collections;
using System.IO;

enum E { A, B }
class C { public int mX; public int P { get => mX; } public int Q { get; set; } public int W { set { mX = value; } } public this(int x) { mX = x; } public virtual int V() => 1; public int this[int i] => i; }
interface IF { int G(); }
static class X { public
static void Ext(this int a) {} public
static T Gen<T>(T a, T b) => a; public
static T Num<T>(T a) where T : IHashable => a; public
static int Arr(int[] a) => 1; public
static void Act(delegate void(int) f) {} public
static int Pars(params int[] a) => 1; public
static mixin MG<T>(T a) { a } }
struct S { public int x; }
struct V2 { public float x, y; public this(float a, float b) { x = a; y = b; } public
static V2 operator+(V2 a, V2 b) => .(a.x + b.x, a.y + b.y); }
class Program {
static mixin Mx(int a) { a + 1 }
static int sN;
static void Vo() {}
static int Loc() { return 1; }

	static int T0()
	{
		int a = 3; E e = .A; S s = .(); C c = scope .(1); String t = scope .("x"); Object ob = c; List<String> ls = scope .(); Dictionary<int, String> di = scope .(); V2 v = .(1, 2); bool b = true; float f = 1; char8 ch = 'a'; int[] ar = scope .(1, 2); delegate int(int) dg = scope (x) => x;
		{ c["a"].ToString(); }                                       // refuse: cannot convert `String` to `int`
		{ X.Gen(1, "a"); }                                           // refuse: `T` of `Gen` is one type, and it is given a `int` and a `String`
		{ X.Gen<int>(1, 2, 3); }                                     // refuse: `Gen` takes 2 arguments, not 3
		{ X.Arr(3); }                                                // refuse: cannot convert `int` to `int[]`
		{ X.Act((q, r) => {}); }                                     // refuse: the lambda has 2 parameters, and `delegate void(int)` has 1
		{ X.Act(=> Vo); }                                            // refuse: `Vo` is `void()`, and no `delegate void(int)`
		{ X.Pars(1, "a"); }                                          // refuse: `Pars` does not take a `String` here
		{ X.Pars("a"); }                                             // refuse: `Pars` does not take a `String` here
		{ let q = v + 1; }                                           // refuse: no `+` takes `V2` and `int`
		{ let q = v * v; }                                           // refuse: no `*` takes `V2` and `V2`
		{ let q = v + s; }                                           // refuse: no `+` takes `V2` and `S`
		{ V2 q = v; q.z = 1; }                                       // refuse: `V2` has no member `z`
		{ V2 q = .(1, "a"); }                                        // refuse: cannot convert `String` to `float`
		{ V2 q = .(1); }                                             // refuse: `V2` takes 2 arguments, not 1
		{ int = 3; }                                                 // refuse: `int` is a type: a variable of it has a name after it
		{ string q = "a"; }                                          // refuse: the type `string` does not exist
		{ let q = t.length; }                                        // refuse: `String` has no member `length`
		{ let q = t.Substring(1, "a"); }                             // refuse: cannot convert `String` to `int`
		{ let q = t.Substring("a"); }                                // refuse: cannot convert `String` to `int`
		{ t.Appendf("{}"); }                                         // refuse: `String` has no method `Appendf`
		{ t.Appendf("{0} {5}", 3); }                                 // refuse: `String` has no method `Appendf`
		{ Console.Writeln("a"); }                                    // refuse: `Console` has no method `Writeln`
		{ ls.Add(3); }                                               // refuse: cannot convert `int` to `String`
		{ ls.Add('a'); }                                             // refuse: cannot convert `char8` to `String`
		{ ls[0] = 3; }                                               // refuse: cannot convert `int` to `String`
		return 0;
	}

	static int T1()
	{
		int a = 3; E e = .A; S s = .(); C c = scope .(1); String t = scope .("x"); Object ob = c; List<String> ls = scope .(); Dictionary<int, String> di = scope .(); V2 v = .(1, 2); bool b = true; float f = 1; char8 ch = 'a'; int[] ar = scope .(1, 2); delegate int(int) dg = scope (x) => x;
		{ ls["a"] = "b"; }                                           // refuse: `List<String>` has no indexer for `String`
		{ for (String q in di) {} }                                  // refuse: cannot convert `(int, String)` to `String`
		{ for (let (q, r, w) in di) {} }                             // refuse: `(q, r, w)` names 3 values, and the tuple has 2
		{ di.Add("a", "b"); }                                        // refuse: cannot convert `String` to `int`
		{ di.TryGetValue(3); }                                       // refuse: `TryGetValue` takes 2 arguments, not 1
		{ if (di.TryGetValue(3, let q)) { int r = q; } }             // refuse: cannot convert `String` to `int`
		{ di.Get(3); }                                               // refuse: `Dictionary<int, String>` has no method `Get`
		{ int q = di[3]; }                                           // refuse: cannot convert `String` to `int`
		{ dg("a"); }                                                 // refuse: cannot convert `String` to `int`
		{ String q = dg(1); }                                        // refuse: cannot convert `int` to `String`
		{ dg = (x) => "a"; }                                         // refuse: cannot convert `String` to `int`
		{ dg += (x) => 3; }                                          // refuse: `+=` adds to an `event`, and `dg` is one `delegate int(int)`
		{ int q = sN.x; }                                            // refuse: `int` has no member `x`
		{ sN = "a"; }                                                // refuse: cannot convert `String` to `int`
		{ Program.sN = "a"; }                                        // refuse: cannot convert `String` to `int`
		{ Loc = 3; }                                                 // refuse: `Program` has no field or property `Loc`, but a method: `Loc(…)` calls it, and `=> Loc` makes a delegate of it
		{ Loc.x = 3; }                                               // refuse: `Program` has no field or property `Loc`, but a method: `Loc(…)` calls it, and `=> Loc` makes a delegate of it
		{ let q = Loc; }                                             // refuse: `Program` has no field or property `Loc`, but a method: `Loc(…)` calls it, and `=> Loc` makes a delegate of it
		{ int? q = "a"; }                                            // refuse: cannot convert `String` to `int?`
		{ int? q = null; int r = q; }                                // refuse: cannot convert `int?` to `int`
		{ Result<int> q = "a"; }                                     // refuse: cannot convert `String` to `Result<int>`
		{ Result<int, String> q = .Err(3); }                         // refuse: cannot convert `int` to `String`
		{ Result<int> q = 3; if (q) {} }                             // refuse: cannot convert `Result<int>` to `bool`
		{ Result<int> q = 3; int r = q.Get("a"); }                   // refuse: cannot convert `String` to `int`
		{ Span<int> q = t; }                                         // refuse: cannot convert `String` to `Span<int>`
		return 0;
	}

	static int T2()
	{
		int a = 3; E e = .A; S s = .(); C c = scope .(1); String t = scope .("x"); Object ob = c; List<String> ls = scope .(); Dictionary<int, String> di = scope .(); V2 v = .(1, 2); bool b = true; float f = 1; char8 ch = 'a'; int[] ar = scope .(1, 2); delegate int(int) dg = scope (x) => x;
		{ Span<int> q = ar; q[0] = "a"; }                            // refuse: cannot convert `String` to `int`
		{ let q = E.A.B; }                                           // refuse: `B` is a case of `E`: write `E.B`
		{ let q = e.Foo; }                                           // refuse: `E` has no member `Foo`
		{ f = "a"; }                                                 // refuse: cannot convert `String` to `float`
		{ f = 1.0; }                                                 // refuse: cannot convert `double` to `float` without a cast
		{ f += 1.0; }                                                // refuse: cannot convert `double` to `float` without a cast
		{ a = f; }                                                   // refuse: cannot convert `float` to `int` without a cast
		{ a = (int)"3"; }                                            // refuse: cannot cast `String` to `int`
		{ ch = "a"; }                                                // refuse: cannot convert `String` to `char8`
		{ ch = a; }                                                  // refuse: cannot convert `int` to `char8` without a cast
		{ a = ch; }                                                  // refuse: cannot convert `char8` to `int` without a cast
		{ b = a; }                                                   // refuse: cannot convert `int` to `bool`
		{ b = 1; }                                                   // refuse: cannot convert `int` to `bool`
		{ b = null; }                                                // refuse: cannot convert `null` to `bool`
		{ b = !a; }                                                  // refuse: cannot convert `int` to `bool`
		{ b++; }                                                     // refuse: no `++` takes `bool`
		{ a = b; }                                                   // refuse: cannot convert `bool` to `int`
		{ a << "a"; }                                                // refuse: no `<<` takes `int` and `String`
		{ a = a << 70; }                                             // refuse: a `int` is not shifted by 70: it has 64 bits
		{ int8 q = 127 + 1; }                                        // refuse: the value 128 does not fit in `int8`
		{ int32 q = 1 << 40; }                                       // refuse: the value 1099511627776 does not fit in `int32`
		{ uint8 q = 256; }                                           // refuse: the value 256 does not fit in `uint8`
		{ int q = 99999999999999999999; }                            // refuse: the value 99999999999999999999 does not fit in any whole number
		{ int q = 0xZZ; }                                            // refuse: `0xZZ` is no number
		{ let q = ar[0..<"a"]; }                                     // refuse: a range goes from a whole number to another, and this is a `String`
		return 0;
	}

	public static void Main() { }
}
