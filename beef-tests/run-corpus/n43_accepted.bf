// expect: 0
// N43: forms that were refused, and are Beef.
using System;
using System.Collections;

class Base { public int mN; public this(int n) { mN = n; } }
class Derived : Base { public this(int n) : base(n) { } public int Twice => mN * 2; }

struct Pos
{
	public int mX;
	public int Y { get; set; }
	public int mZ = 5;

	public this(int x) { mX = x; Y = x + 1; }
	public this() { this = .(7); }
	public this(int x, bool b)
	{
		switch (x)
		{
		case 1: mX = 10;
		default: mX = 20;
		}
		if (b)
			Y = 1;
		else
			this.Y = 2;
	}
}

class Program
{
	const int cWide = 4;

	static bool Get(int n, out int a) { a = n; return n > 0; }

	static int Pointers()
	{
		int n = 1;
		void* p = &n;
		*((int*)p) = 5;
		*(int*)p += 1;
		return n;
	}

	static int Loops()
	{
		Base[] bases = scope .(scope Derived(1), scope Derived(2), scope Derived(3));
		int sum = 0;
		for (Derived d in bases)
		{
			if (d.mN == 2) continue;
			sum += d.Twice;
		}
		List<float> fs = scope .() { 1.5f, 2.5f };
		for (int i in fs) sum += i;
		// Out of both.
		Outer: // (a label and a comment)
		for (int i < 5)
		{
			for (int j < 5)
			{
				if (i * j == 6)
					break Outer;
				sum++;
			}
		}
		for (int i in scope int[sum]) sum += i + 1;
		for (let i in (scope uint8[3])) sum += i + 1;
		return sum;
	}

	static int Conditions()
	{
		int n = 0;
		if (Get(0, var a) || Get(2, var b)) n += a + 1;
		if (!Get(3, var c) || !Get(4, var d) || d < c) return 99;
		n += c;
		if (cWide == 4 && sizeof(int32) == 4) n += 10;
		char8 high = '\x80';
		if ((int)high == 128) n += 100;
		char16 half = '\u{D800}';
		if ((int)half == 0xD800) n += 1000;
		return n;
	}

	static int Main()
	{
		Console.WriteLine("{} {} {}", Pointers(), Loops(), Conditions());
		let p = Pos(3); let q = Pos(); let r = Pos(1, true); let s = Pos(2, false);
		Console.WriteLine("{} {} {} | {} {} | {} {} | {} {}", p.mX, p.Y, p.mZ, q.mX, q.Y, r.mX, r.Y, s.mX, s.Y);
		if (Pointers() != 6 || Loops() != 51 || Conditions() != 1114) return 1;
		return p.Y + q.Y + r.Y + s.Y == 15 ? 0 : 2;
	}
}
