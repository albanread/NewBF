// N43: what can be a key: an array, a pointer, a delegate and an object by
// where they are, a `T?` by what it has, and a type that says how.
// expect: 42
using System;
using System.Collections;

enum Kind { case Small; case Big; }
class Thing { public int mN; public this(int n) { mN = n; } }
struct Cell : IHashable
{
	public int x, y;
	public this(int x, int y) { this.x = x; this.y = y; }
	public int GetHashCode() => x * 31 + y;
}
delegate int Fn();

class Program
{
	static int Count<K>(params K[] keys) where K : IHashable
	{
		let seen = scope HashSet<K>();
		for (let k in keys)
			seen.Add(k);
		return seen.Count;
	}

	static int Main()
	{
		int bad = 0;

		int[] a = scope .(1, 2), b = scope .(1, 2);
		let arrays = scope Dictionary<int[], String>();
		arrays[a] = "a";
		arrays[b] = "b";
		if (arrays.Count != 2 || arrays[a] != "a" || arrays[b] != "b") bad++;

		int n = 3, m = 3;
		let places = scope Dictionary<int*, int>();
		places[&n] = 1;
		places[&m] = 2;
		places[&n] += 10;
		if (places[&n] != 11 || places[&m] != 2) bad++;

		Fn f = scope () => 1, g = scope () => 2;
		let calls = scope Dictionary<Fn, int>();
		calls[f] = 10;
		calls[g] = 20;
		if (calls[f] + f() + calls[g] + g() != 33) bad++;

		let maybe = scope Dictionary<int?, String>();
		maybe[null] = "none";
		maybe[4] = "four";
		int? four = 4;
		if (maybe[null] != "none" || maybe[four] != "four" || maybe.ContainsKey(5)) bad++;

		let one = scope Thing(1), other = scope Thing(1);
		if (Count<Thing>(one, other, one) != 2) bad++;
		if (Count<Cell>(.(1, 2), .(2, 1), .(1, 2)) != 2) bad++;
		if (Count<Kind>(.Small, .Big, .Small) != 2) bad++;
		if (Count<StringView>("a", "b", "a") != 2) bad++;

		return 42 - bad;
	}
}
