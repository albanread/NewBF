// N43: what is given where another thing is wanted.
using System;
using System.Collections;

enum E { A, B }
enum P { case X(int a); case Y; }
struct S { public int x; public int y; }
class C
{
	public int mX;
	public static int sZ;
	public static int SP => 4;
	public static int SM() => 1;
	public this(int x) { mX = x; }
}
interface IF { int G(); }
static class U
{
	public static int H(int a, String b = "x") => a;
	public static void Out(out int a) { a = 1; }
	public static void Ref(ref int a) { a = 1; }
	public static T Mk<T>() where T : new, delete, class => new T();
}

class Program
{
	static int Two() => 2;
	static int Two(int a) => a;

	static void Places()
	{
		int a = 3;
		U.Out(a);          // refuse: `Out` takes `a` by `out`
		U.Out(ref a);      // refuse: write `out a`
		U.Ref(a);          // refuse: `Ref` takes `a` by `ref`
		U.Ref(out a);      // refuse: write `ref a`
		U.Out(out a);
		U.Ref(ref a);
	}

	static void Made()
	{
		let a = new C();             // refuse: `C` has no constructor without arguments
		let b = scope C(1, 2);       // refuse: `C` takes 1 argument, not 2
		let c = scope IF();          // refuse: cannot make a `IF`: it is an interface
		let d = U.Mk<C>();           // refuse: `Mk` wants `T : new`
		P e = .X;                    // refuse: the case `X` of `P` has values
		let f = P.X;                 // refuse: the case `X` of `P` has values
		let g = P.X(1, 2);           // refuse: the case `X` of `P` has 1 value, not 2
		P h = .Y;
		P i = .X(3);
	}

	static void Typed()
	{
		S s = .();
		int a = 3;
		(int, int) t = (1, "a");     // refuse: cannot convert `String` to `int`
		let (b, c) = s;              // refuse: want a tuple, and `S` is none
		let (d, e) = (1, 2, 3);      // refuse: names 2 values, and the tuple has 3
		var f;                       // refuse: `f` needs a value here, or its type
		let g = null;                // refuse: `null` does not tell what `g` is
		let h = .A;                  // refuse: `.A` does not tell what `h` is
		let i = default;             // refuse: `default` does not tell what `i` is
		char8 j = 'é';               // refuse: does not fit in `char8`
		char32 k = 'é';
		int l = .A;                  // refuse: `int` has no `.A`
		E m = .A | 1;                // refuse: no `|` takes `E` and `int`
		const int n = a;             // refuse: `const n` wants a constant, and `a` is none
	}

	static void Standing()
	{
		C c = scope .(1);
		int a = c.sZ;                // refuse: `sZ` is static: write `C.sZ`
		c.sZ = 3;                    // refuse: `sZ` is static: write `C.sZ`
		a = c.SP;                    // refuse: `SP` is static: write `C.SP`
		a = c.SM();                  // refuse: `SM` is static: write `C.SM`
		C.mX = 3;                    // refuse: `mX` of `C` is not `static`
		a = C.sZ + C.SP + C.SM();
	}

	static void Counted()
	{
		List<int> li = scope .();
		Dictionary<String, int> di = scope .();
		U.H();                       // refuse: `H` takes 1 or 2 arguments, not none
		U.H(1, "a", 3);              // refuse: `H` takes 1 or 2 arguments, not 3
		Two(1, 2);                   // refuse: `Two` takes 0 or 1 arguments, not 2
		li.Add();                    // refuse: `Add` takes 1 argument, not none
		li["a"] = 3;                 // refuse: `List<int>` has no indexer for `String`
		di[3] = 3;                   // refuse: cannot convert `int` to `String`
	}

	public static void Main() { }
}
