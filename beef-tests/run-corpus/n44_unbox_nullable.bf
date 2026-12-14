// expect: 0
// N44: `(int?)o` of an `Object`: null, or the value in the box.
using System;

struct Sized { public float mF; public int mK; }

class Program
{
	static T? Back<T>(Object o) where T : struct { return (T?)o; }

	static int Main()
	{
		int? n = 4; int? none = null;
		Object o = n, p = none;
		if (((int?)o).Value != 4 || ((int?)p).HasValue || p != null) return 1;
		let a = (int?)o;
		let b = (int?)p;
		if (a.Value != 4 || b != null || (o as int?).Value != 4) return 2;
		Object s = scope box Sized() { mF = 1.5f, mK = 3 };
		let c = (Sized?)s;
		if (c.Value.mF != 1.5f || c.Value.mK != 3 || ((Sized?)p).HasValue) return 3;
		if (Back<int>(o).Value != 4 || Back<Sized>(p).HasValue || Back<Sized>(s).Value.mK != 3) return 4;
		return 0;
	}
}
