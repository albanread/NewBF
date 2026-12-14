// expect: 42
// N43: a choice of texts inside another choice, and one that is added to (it
// was a number), and the number of an enum's case from a fraction.
using System;

enum Sizes { Two = (int)2.7f, Word = sizeof(int32), Pair = sizeof(double) * 2, After }

class Program
{
	static void Put(Object o, String to) { to.Append(o == null ? "-" : "+"); o?.ToString(to); }

	static int Main()
	{
		let s = scope String();
		for (int n in int[?](1, 5, 20))
		{
			Put(n > 3 ? n < 10 ? "in" : "high" : "low", s);
			Object o = n > 3 ? (n < 10 ? "in" : "high") : "low";
			o.ToString(s);
			Put((n > 3 ? "a" : "b") + "c", s);
			String t = (n > 3 ? "x" : "y") + (n > 10 ? "1" : "2");
			s.Append(t);
		}
		if (s != "+lowlow+bcy2+inin+acx2+highhigh+acx1") return 1;
		if (Sizes.Two.Underlying != 2 || Sizes.Word.Underlying != 4 || Sizes.After.Underlying != 17) return 2;
		return 42;
	}
}
