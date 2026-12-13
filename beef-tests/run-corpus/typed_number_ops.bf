// expect: 42
// N41: the numbers a `struct Id : int64` is made of: ordered, added, stepped and negated; ordering two stopped the program.
using System;
using System.Collections;

struct Id : int64 { public this(int64 v) { this = (Id)v; } }
struct Degrees : float { public this(float v) { this = (Degrees)v; } }

class Program
{
	public static int32 Main()
	{
		int bad = 0;
		Id t = .(5), u = .(6);
		if (!(t < u) || t > u || !(t <= .(5)) || (t <=> u) >= 0 || t == u || !(t != u)) bad |= 1;
		Id sum = t + u, less = t - u;
		if ((int64)sum != 11 || (int64)less != -1) bad |= 2;
		let b = t + 1;
		Id c = b;
		Id d = 2 + t;
		if ((int64)c != 6 || (int64)d != 7) bad |= 4;
		c += 2;
		c -= t;
		Id was = c++;
		if ((int64)was != 3 || (int64)c != 4 || (int64)(-c) != -4) bad |= 8;
		Degrees x = .(1.5f), y = .(2.5f);
		if ((float)(x + y) != 4 || !(x < y) || (float)-x != -1.5f) bad |= 16;
		List<Id> all = scope .() { .(3), .(1), .(2) };
		all.Sort();
		if ((int64)all[0] != 1 || (int64)all[2] != 3) bad |= 32;
		return bad == 0 ? 42 : (int32)bad;
	}
}
