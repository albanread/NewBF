// expect: 0
// N37: the loop variable has its declared type (`for (int32 i < n)` had the
// bound's, `for (double d in ints)` read the integer's bits); unsigned ranges;
// `for (int i <= n)`; `var p = this;` in a struct copies it; `this = v;`.
using System;
using System.Collections;

struct Pt
{
	public int x;
	public this(int a) { x = a; }
	public Pt Moved(int d) { var p = this; p.x += d; return p; }
	public Pt Old() mut { let o = this; x = -1; return o; }
	public Pt Max(Pt o) => x > o.x ? this : o;
	public void Swap(ref Pt o) mut { let t = this; this = o; o = t; }
}

class Program
{
	static int32 sBad = 0;
	static void T(StringView n, bool ok) { if (ok) return; sBad++; Console.WriteLine("BAD {}", n); }

	static int32 Main()
	{
		uint8 n = 200;
		int c = 0;
		for (uint8 i < n) c++;
		for (uint8 i <= n) c++;
		for (uint8 i in 0..<n) c++;
		for (let i <= 3) c++;
		T("unsigned", c == 605);

		int32 last = 0;
		for (int32 i < 3) last = i * 2000000000;
		T("int32 bound", last == -294967296);
		for (int32 i in 0..<3) { Object o = i; T("int32 range", o is int32); }
		c = 0;
		for (int32 i < 10) { i++; c++; }
		T("changed inside", c == 5);

		let l = scope List<int32>() { 1, 2 };
		double sum = 0;
		for (double d in l) sum += d / 4;
		int[] a = scope int[](1, 2);
		for (double d in a) sum += d / 4;
		int[2] f = .(1, 2);
		for (double d in f) sum += d / 4;
		T("converted", sum == 2.25);
		for (Object o in f) T("boxed", o is int);
		let names = scope List<String>() { "a", "bc" };
		for (StringView v in names) sum += v.Length;
		T("views", sum == 5.25);

		Pt p = .(1);
		Pt q = .(5);
		T("copy", p.Moved(2).x == 3 && p.x == 1 && p.Old().x == 1 && p.x == -1);
		T("choice", p.Max(q).x == 5 && q.Max(p).x == 5);
		p.Swap(ref q);
		T("this =", p.x == 5 && q.x == -1);
		return sBad;
	}
}
