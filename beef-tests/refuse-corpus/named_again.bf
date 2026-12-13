using System;

// N42: a local with the name of another is a warning, not an error, as it is
// upstream: the name means the new one until its block ends.
class Program
{
	static int F(int a)
	{
		int a = 4; // warn: the name `a` is a parameter's already: `var a;` makes a copy
		return a;
	}
	static int G(int a)
	{
		var a;
		a++;
		return a;
	}
	static int Main()
	{
		int x = 1;
		int x = 2; // warn: the name `x` is a variable's already
		{
			int x = 5; // warn: the name `x` is a variable's already
			x++;
		}
		for (int i < 3)
		{
			let i = 5; // warn: the name `i` is a variable's already
		}
		for (int i < 3) { }
		delegate int(int) d = scope (x) => { int y = x; return y; };
		int y = d(1);
		int Local(int x) { int n = x; return n; }
		switch (x)
		{
		case 1: int n = 1; x = n;
		case 2: int n = 2; x = n;
		}
		return x + y + F(1) + G(1) + Local(1);
	}
}
