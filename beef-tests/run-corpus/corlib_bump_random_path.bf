// expect: 0
// N38: BumpAllocator, Random (the same numbers as upstream's for a seed),
// Path, Stopwatch, and the String and Dictionary calls real programs use.
using System;
using System.Collections;
using System.Diagnostics;
using System.IO;

class Node
{
	public static int sGone;
	public int mVal;
	public Node mNext;
	public this(int val, Node next) { mVal = val; mNext = next; }
	public ~this() { sGone++; }
}

class Program
{
	static int32 Main()
	{
		{
			let bump = scope BumpAllocator();
			Node first = null;
			for (int i < 1000) first = new:bump Node(i, first);
			int sum = 0;
			for (Node n = first; n != null; n = n.mNext) sum += n.mVal;
			if (sum != 499500) return 1;
			let quiet = scope BumpAllocator(.Ignore);
			new:quiet Node(1, null);
		}
		if (Node.sGone != 1000) return 2;

		let r = scope Random(92968);
		let again = scope Random(92968);
		for (int i < 100)
		{
			double d = r.NextDouble();
			if (d < 0 || d >= 1 || d != again.NextDouble()) return 3;
		}
		int n = r.Next(10);
		if (n < 0 || n >= 10) return 4;

		let dir = scope String();
		Path.GetDirectoryPath("/a/b/c.txt", dir);
		if (dir != "/a/b") return 5;
		let name = scope String();
		Path.GetFileNameWithoutExtension("/a/b/c.txt", name);
		if (name != "c") return 6;

		let watch = scope Stopwatch();
		watch.Start();
		watch.Stop();
		if (watch.ElapsedMilliseconds < 0) return 7;

		String s = scope String("Hello World");
		if (!s.StartsWith("HELLO", .OrdinalIgnoreCase) || s.StartsWith("HELLO", .Ordinal)) return 8;
		if (!s.EndsWith("world", .OrdinalIgnoreCase) || s.CStr()[s.Length] != 0) return 9;
		s.Remove(5, 6);
		s.Remove(0);
		s.Insert(0, "J");
		if (s != "Jello") return 10;

		let d = scope Dictionary<String, int>();
		String* key; int* val;
		if (!d.TryAdd("one", out key, out val)) return 11;
		*val = 1;
		if (d.TryAdd("one", out key, out val) || *val != 1 || d["one"] != 1) return 12;
		return 0;
	}
}
