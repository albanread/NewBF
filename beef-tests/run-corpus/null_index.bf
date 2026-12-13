// expect: 42
// N41: `a?[i]`, an index after `a?.b`, the value of an enum's own `x++`, and
// a default left out before `params`.
using System;
using System.Collections;

enum Dir
{
	case North; case East; case South; case West;
	public static Dir operator++(Dir d) { return (Dir)(((int)d + 1) % 4); }
	public static Dir operator--(Dir d) { return (Dir)(((int)d + 3) % 4); }
}

class Node
{
	public int mValue = 3;
	public int[] mItems = new .(7, 8, 9) ~ delete _;
	public List<String> mNames = new .() { "a", "b" } ~ delete _;
	public Node[] mKids ~ delete _;
	public Node mNext;
	public Dir mDir = .East;
	public int this[int i] { get { return i * 2; } }
}

class Program
{
	static int sAsked;
	static int At() { sAsked++; return 1; }

	static int Sum(int a, int b = 5, params int[] rest)
	{
		int s = a * 100 + b * 10;
		for (int x in rest)
			s += x;
		return s;
	}
	static int Text(String p = "x", float f = -1.5f, params Span<Object> rest)
	{
		return p.Length * 100 + (int)(f * 10) + rest.Length;
	}

	public static int32 Main()
	{
		int bad = 0;
		Node n = scope .();
		Node none = null;
		n.mKids = new Node[2];
		n.mKids[0] = n;

		int? a = n?[3];
		int? b = none?[3];
		if (a != 6 || b.HasValue || (none?[At()] ?? 77) != 77 || sAsked != 0) bad++;
		let c = n?.mItems[At()];
		var d = none?.mItems[At()];
		if (c.Value != 8 || d.HasValue || sAsked != 1) bad++;
		if (n?.mNames[1] != "b" || none?.mNames[1] != null) bad++;
		if (n.mKids?[0]?.mValue != 3 || n.mKids?[1]?.mValue != null) bad++;
		Node k = n?.mKids[0];
		Node g = n.mNext?.mKids[0];
		if (k != n || g != null) bad++;
		int[] no = null;
		String s = "abc";
		char8? e = s?[1];
		if (no?[0] != null || e != 'b') bad++;
		bool yes = true;
		int r = yes ?n.mItems[0]:0;
		if (r != 7) bad++;

		Dir x = .West;
		Dir was = x++;
		if (was != .West || x != .North || n.mDir-- != .East || n.mDir != .North) bad++;
		Dir[2] ds = .(.North, .South);
		int i = 1;
		if (ds[i]++ != .South || ds[1] != .West || ds[0] != .North) bad++;

		if (Sum(1) != 150 || Sum(1, 2) != 120 || Sum(1, 2, 3, 4) != 127) bad++;
		if (Text() != 85 || Text("ab") != 185 || Text("ab", 1, 2, "c") != 212) bad++;
		return bad == 0 ? 42 : (.)bad;
	}
}
