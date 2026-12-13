// N43: what is declared twice, and a struct's constructor that forgets a field.
using System;
using System.Collections;

class Twice
{
	public void A(int a) { }
	public int A(int b) => b;                      // refuse: a method `A` with these parameters has already been declared, at line 7
	public void A(float a) { }
	public void B<T>(T a) { }
	public void B<U>(U a) { }                      // refuse: a method `B` with these parameters has already been declared, at line 10
	public void B<U>(U a) where U : class { }
	public this(int a) { }
	public this(int b) { }                         // refuse: `this` with these parameters has already been declared, at line 13
	public static int operator+(Twice a, int b) => 1;
	public static int operator+(Twice a, int c) => 2;   // refuse: `operator+` with these parameters
	static mixin M(int a) { a }
	static mixin M(int b) { b }                    // refuse: a mixin `M` with these parameters
	public void C(ref int a) { }
	public void C(int a) { }
	enum Inner { A }
	struct Inner { }                               // refuse: a type named `Inner` has already been declared here
}
class Once { }
class Once { }                                     // refuse: a type named `Once` has already been declared here
class Once<T> { }

struct Place
{
	public int mX, mY = 4, mZ;
	public int Wide { get; set; }
	public this(int x) { mX = x; }                 // refuse: can end here without one for `mZ`, `Wide`
	public this(int x, int y)
	{
		mX = x; Wide = y;
		if (x > y)
			mZ = 1;
	}                                              // refuse: can end here without one for `mZ`
	public this(String s)
	{
		mX = 1; Wide = 2;
		if (s == null)
			return;                                // refuse: can end here without one for `mZ`
		mZ = 3;
	}
	public this() { this = default; }
	public this(float f) : this() { }
	public this(bool b) { Fill(); }
	void Fill() mut { mX = 1; mZ = 2; Wide = 3; }
}

class Asks<T> where T : IDisposable { }
class Below : Asks<int> { }                        // refuse: `Asks` wants `T : IDisposable`, which `int` is not
class Thrown : IDisposable { public void Dispose() { } }

class Program
{
	static bool Get(int n, out int a) { a = n; return n > 0; }
	static void E<A, B>() where A : IEnumerable<B> { }

	static void Pairs(Dictionary<int, String> all) { for (String q in all) { } }   // refuse: cannot convert

	static void Asked()
	{
		let a = scope Asks<Thrown>();
		let b = scope Asks<String>();               // refuse: `Asks` wants `T : IDisposable`, which `String` is not
		E<List<int>, int>();
		E<List<int>, String>();                     // refuse: `E` wants `A : IEnumerable<B>`
		String? s = null;                           // refuse: a `String` can be null as it is
		List<int[]?> l = null;                      // refuse: can be null as it is
		int? n = null;
	}

	static int Skipped()
	{
		if (Get(1, var a) || Get(2, var b)) { return a; }
		if (Get(1, var c) || Get(2, var d)) { return d; }   // refuse: `d` is read before it has a value
		if (!(Get(1, var e) && Get(2, var f))) { return f; }   // refuse: `f` is read before it has a value
		if (Get(1, var g) && Get(2, var h)) { return h; }
		if (!Get(1, var i) || !Get(2, var j) || j > i) { return 0; }
		return i;
	}

	static void Main() { }
}
