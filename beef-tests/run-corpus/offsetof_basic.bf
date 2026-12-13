// expect: 0
// N28: `offsetof(T, field)` reads the same layout `sizeof` does: natural
// struct fields, a struct over a base, and a payload-free class's fields.
// N42: the fields of a struct that does not say `[Ordered]` lie widest first.
using System;

class Program {
	struct Pair { public int32 a; public int32 b; public int8 c; public int64 d; }
	[Ordered] struct Kept { public int32 a; public int32 b; public int8 c; public int64 d; }
	struct Base { public int32 x; public int8 y; }
	struct Derived : Base { public int8 z; }

	public static int32 Main() {
		int32 bad = 0;
		if (offsetof(Kept, a) != 0 || offsetof(Kept, b) != 4) { bad |= 1; }
		if (offsetof(Kept, c) != 8 || offsetof(Kept, d) != 16) { bad |= 2; }
		if (offsetof(Pair, d) != 0 || offsetof(Pair, a) != 8 || offsetof(Pair, b) != 12 || offsetof(Pair, c) != 16) { bad |= 8; }
		if (sizeof(Pair) != 17 || strideof(Pair) != 24 || sizeof(Kept) != 24) { bad |= 16; }
		if (offsetof(Derived, z) != 5 || sizeof(Derived) != 6) { bad |= 4; }
		return bad;
	}
}
