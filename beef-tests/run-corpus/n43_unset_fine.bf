// expect: 42
// N43: places that are written before they are read: a struct field by field,
// an array of a fixed length, a variable set on every way, and a lambda that
// reads what has its value by then. And `d[.() { mX = 3 }]`.
using System;
using System.Collections;

class Node { public int mV; }

struct Pt : IHashable
{
	public int mX;
	public int mY;
	public int GetHashCode() => mX;
}

class Program
{
	static int Run(delegate int(int) f) => f(3);

	static void Make(out Node n, bool some)
	{
		if (some)
			n = new Node();
		else
			n = new Node() { mV = 5 };
		n.mV++;
	}

	static int Main()
	{
		Pt p;
		p.mX = 1;
		p.mY = 2;
		int[2] a;
		a[0] = 3;
		a[1] = 4;
		if (p.mX + p.mY + a[0] + a[1] != 10) return 1;

		Node n;
		Make(out n, false);
		int v = n.mV;
		delete n;
		if (v != 6) return 2;

		int k;
		if (v > 5) k = 10; else k = 20;
		if (Run(scope (x) => x + k) != 13) return 3;
		int y;
		if (Run(scope (y) => { int q; q = y; return q; }) != 3) return 4;
		y = 1;
		delegate int(int) f = null;
		f = scope [&] (i) => i < 2 ? 1 : i * f(i - 1);
		if (f(4) != 24 || y != 1) return 5;

		let d = scope Dictionary<Pt, int>();
		d[.() { mX = 3, mY = 1 }] = 4;
		if (d[.() { mX = 3, mY = 1 }] != 4 || d.Count != 1) return 6;
		return 42;
	}
}
