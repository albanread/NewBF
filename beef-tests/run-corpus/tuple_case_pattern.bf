// expect: 0
// N28: a tuple case pattern with declarations, `t case (int64 p, int64? q)`:
// each declared element binds its field (converted to its type); a value
// element must equal its field. (`let pair = (a, (int64?)3)` needs a tuple
// shape NewBF registers only from literals and declared types: not yet.)
using System;

class Program {
	public static int32 Main() {
		int32 bad = 0;
		int64 a = 1024;
		(int64, int64?) pair = (a, 3);
		if (pair case (int64 p, int64? q)) {
			if (p != 1024 || q != 3) { bad |= 1; }
		} else { bad |= 1; }

		let three = (1, 2, 3);
		if (three case (1, int b, int c)) {
			if (b + c != 5) { bad |= 2; }
		} else { bad |= 2; }
		if (three case (7, int d, int e)) { bad |= 4; }
		return bad;
	}
}
