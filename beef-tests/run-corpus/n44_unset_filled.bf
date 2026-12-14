// expect: 0
// N44: local functions, lambdas and local mixins beside variables that get
// their values later, and structs filled in field by field.
using System;

struct Pair { public int a, b; public int Sum() => a + b; }
struct Base { public int w; }
struct Deep : Base { public Pair p; public int z; public int Sum() => p.Sum() + z + w; }
struct Ctor { Pair p; int z; public this() { p.a = 1; p.b = 4; z = 2; } public int Sum() => p.Sum() + z; }
[Union] struct Either { public int32 i; public float f; }
struct Holds { public Either u; public int[3] arr; public int k; }
struct Two<T> { public T a, b; }
struct Grown { public int a; }
extension Grown { public int mMore; }

class Program {
	static int Later() { int n; int L() { return n; } n = 5; return L(); }
	static int Own() { int n; int S() { n = 5; return n; } return S(); }
	static int Through() { int n; int A() => n; int B() => A() + 1; n = 3; return B(); }
	static int Refers() { int n; delegate void() d = scope [&] () => { n = 7; }; d(); return n; }
	static int Mixed() { int n; mixin Set() { n = 3; } Set!(); return n; }
	static int Breaks() { int n = 0; mixin Step(int i) { if (i == 3) break; n++; } for (int i < 9) { Step!(i); } return n; }
	static int Nested() { int n; int L() { int m; int K() => m + n; m = 3; return K(); } n = 5; return L(); }
	static int Outs() { int n; void L(out int a) { a = 6; } L(out n); return n; }
	static int Over() { int n; int L(int a) => n + a; int L() => 4; int r = L(); n = 2; return r * 10 + L(3); }
	static int Round() { int n, t = 0; void Add() { t = t * 10 + n; } for (n = 1; n < 4; n++) Add(); return t; }
	static void Fill(out Pair p) { p.a = 1; p.b = 2; }
	static int Parts() { Pair s; s.a = 1; s.b = 2; Pair t; Fill(out t); Deep d; d.p = t; d.z = 10; d.w = 20; Deep e; e.p.a = 1; e.p.b = 1; e.z = 1; e.w = 1; return s.Sum() + d.Sum() + e.Sum(); }
	static int Others() { Holds h; h.u.i = 4; h.arr[0] = 2; h.arr[1] = 3; h.k = 1; let c = h; Two<int> t; t.a = 1; t.b = 2; let u = t; Grown g; g.a = 9; let f = g; return c.u.i + c.arr[1] + c.k + u.b + f.a; }

	static int Main() {
		int bad = 0;
		if (Later() != 5 || Own() != 5 || Through() != 4) bad |= 1;
		if (Refers() != 7 || Mixed() != 3 || Breaks() != 3) bad |= 2;
		if (Nested() != 8 || Outs() != 6 || Over() != 45 || Round() != 123) bad |= 4;
		if (Parts() != 40 || Ctor().Sum() != 7) bad |= 8;
		if (Others() != 19) bad |= 16;
		return bad;
	}
}
