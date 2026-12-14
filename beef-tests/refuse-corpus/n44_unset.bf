// N44: a local function, a lambda and a local mixin read what has its value
// where they are first called; a struct has its value once all its fields do.
using System;

struct Pair { public int a, b; public int Sum() => a + b; }
struct Deep { public Pair p; public int z; public int Sum() => p.Sum() + z; }
struct Two<T> { public T a, b; }
class Cell { public int v; }
struct Held { public Cell c; public int k; }
struct Ctor { Pair p; int z; public this() { p.a = 1; z = 2; } public int Sum() => p.a + z; } // refuse: without one for `p`

class Program {
	static int Read() { int n; int L() { return n; } return L(); } // refuse: `n` is read before
	static int Arrow() { int n; int L() => n; int r = L(); n = 1; return r + n; } // refuse: `n` is read before
	// What only a local function gives a value has none, for upstream.
	static int SetIn() { int n; void S() { n = 5; } S(); return n; } // refuse: `n` is read before
	static int Other() { int n; int A() => n; int B() { n = 3; return A(); } return B(); } // refuse: `n` is read before
	static int Generic() { int n; int L<T>(T t) { return n; } int r = L<int>(3); n = 1; return r; } // refuse: `n` is read before
	static int Inner() { int L() { int m; int K() => m; int r = K(); m = 3; return r; } return L(); } // refuse: `m` is read before
	static int Value() { int n; int L() => n; delegate int() d = scope => L; n = 2; return d(); } // refuse: `n` is read before
	static int Refers() { int n; delegate int() d = scope [&] () => n; n = 4; return d(); } // refuse: `n` is read before
	static int Mixed() { int n; mixin M() { n } int r = M!(); n = 1; return r; } // refuse: `n` is read before

	static int Part() { Pair s; s.a = 1; return s.b; } // refuse: `s.b` is read before
	static int Whole() { Pair s; s.a = 1; return s.Sum(); } // refuse: all of it has a value: `b` has none
	static int Inside() { Deep s; s.p.a = 1; s.z = 3; return s.Sum(); } // refuse: `b` has none
	static int OfType() { Two<int> s; s.a = 4; let t = s; return t.a; } // refuse: `s` is read before
	static int Way(bool c) { Pair s; s.a = 1; if (c) s.b = 1; return s.a + s.b; } // refuse: `s.b` is read before
	static int Object() { Held s; s.c.v = 5; return 1; } // refuse: `s.c` is read before
	static void Out(out Pair s) { s.a = 1; } // refuse: `out` parameter `s`
	static int Main() { return 0; }
}
