// expect: 3
// N8: a non-constant field initializer (`= new int32[3]`) runs at
// construction (it was silently dropped, leaving the field null), and a
// `T[]` field supports `.Count` and `delete` like an array local.
class Grid {
	public int32[] mItems = new int32[3];
}
class Program {
	public static int32 Main() {
		let g = scope Grid();
		if (g.mItems == null) { return 99; }
		let n = (int32)g.mItems.Count;
		delete g.mItems;
		return n;
	}
}
