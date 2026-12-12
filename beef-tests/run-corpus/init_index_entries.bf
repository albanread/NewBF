// expect: 0
// N33: `[k] = v` entries in a collection initializer call the type's
// indexer setter, in order with the other entries (Generics.bf:460):
// `scope .() { (1, "Foo"), [2] = "Bar" }` on a dictionary; on a list,
// `[0] = 9` after the `Add`s overwrites the first element; a user type's
// two-index indexer takes `[1, 2] = 5`.
using System;
using System.Collections;

class Grid
{
	public int[6] mCells;
	public int this[int r, int c]
	{
		get { return mCells[r * 3 + c]; }
		set { mCells[r * 3 + c] = value; }
	}
}

class Program
{
	static int32 Main()
	{
		int32 bad = 0;
		Dictionary<int, String> dict = scope .() { (1, "Foo"), [2] = "Bar" };
		if (dict[1] != "Foo") { bad |= 1; }
		if (dict[2] != "Bar") { bad |= 2; }
		if (dict.Count != 2) { bad |= 4; }
		List<int> l = scope .() { 1, 2, 3, [0] = 9 };
		if (l[0] != 9 || l.Count != 3) { bad |= 8; }
		Grid g = scope .() { [1, 2] = 5, [0, 1] = 7 };
		if (g[1, 2] != 5 || g.mCells[1] != 7) { bad |= 16; }
		return bad;
	}
}
