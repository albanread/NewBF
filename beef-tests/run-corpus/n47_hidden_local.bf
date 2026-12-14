// expect: 24
// N47: `@x` is the `x` that an inner `var x;` hides.
using System;
using System.Collections;
struct Sp { public int a, b; }
class Program
{
	public static int32 Main()
	{
		var l = scope List<Sp>();
		l.Add(.() { a = 5, b = 1 });
		int r = 0;
		var chk = ref l[0];
		if (chk.a == 5)
		{
			var chk;
			@chk.a = 9;
			chk.b = 100;
			r += chk.a;   // 5: the copy
		}
		return (int32)(r + l[0].a * 2 + l[0].b); // 5+18+1
	}
}
