// expect: 0
// N28: a typed tuple declaration `(int64 x, int64? y) = (a, 3);` declares
// each element (with a nullable or pointer element type too); `@@y` names
// the `y` that a `@y` declaration shadows; `(int32)*p` casts `*p`.
using System;

class Program {
	static (int, int) Two() => (4, 5);

	public static int32 Main() {
		int32 bad = 0;
		int64 a = 1024;
		(int64 x, int64? y) = (a, 3);
		if (x != 1024 || y != 3) { bad |= 1; }
		int64 v = 7;
		(int64 w, int64* z) = (a, &v);
		if (w != 1024 || *z != 7) { bad |= 2; }
		// a primitive type in parentheses is a cast: `(int32)*z` is not `int32 * z`
		if ((int32)*z != 7) { bad |= 16; }
		(int p, int q) = Two();
		if (p + q != 9) { bad |= 4; }

		int s = 10;
		int @s = 20;
		if (@s != 20 || @@s != 10) { bad |= 8; }
		return bad;
	}
}
