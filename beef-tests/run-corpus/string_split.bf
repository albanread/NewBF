// expect: 306
// corlib String.Split(char8): an enumerator of the parts, each a view into the
// string (N40: as upstream's; it was an array of new Strings).
//   "a,bb,ccc".Split(',') → "a", "bb", "ccc"  (3 of them, lengths 1/2/3)
using System;
using System.Collections;
class Program {
	public static int32 Main() {
		String s = new String("a,bb,ccc");
		let parts = scope List<StringView>();
		for (let p in s.Split(',')) parts.Add(p);
		int32 r = (int32)parts.Count * 100;   // 300
		r = r + (int32)parts[0].Length;       // + 1
		r = r + (int32)parts[1].Length;       // + 2
		r = r + (int32)parts[2].Length;       // + 3
		delete s;
		return r;                             // 306
	}
}
