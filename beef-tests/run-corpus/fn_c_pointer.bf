// expect: 0
// N40: a `function` is a C function pointer: passed to C, kept in a C table, cast to a pointer and back.
using System;
[CRepr] struct Ops { public function int32(int32) f; public function int32(void*, void*) cmp; }
class Program
{
	[CLink] static extern void qsort(void* p, uint n, uint sz, function int32(void*, void*) cmp);
	static int32 Cmp(void* a, void* b) => *(int32*)a - *(int32*)b;
	static int32 Dbl(int32 a) => a * 2;
	static int Main()
	{
		int32[4] a = .(4, 1, 3, 2);
		qsort(&a, 4, 4, => Cmp);
		if (a[0] != 1 || a[1] != 2 || a[3] != 4) return 1;
		Ops o; o.f = => Dbl; o.cmp = => Cmp;
		qsort(&a, 4, 4, o.cmp);
		void* raw = (void*)o.f;
		let g = (function int32(int32))raw;
		if (g(21) != 42) return 2;
		function int32(int32) h = => Dbl;
		void* raw2 = (void*)h; let g2 = (function int32(int32))raw2; if (g2(4) != 8) return 3;
		return 0;
	}
}
