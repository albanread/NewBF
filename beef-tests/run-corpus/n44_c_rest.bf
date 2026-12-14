// expect: 0
// N44: C functions that end in `...`: a small number goes as an `int32`, a
// `float` as a `double`, a `String` as its text; what goes past the registers.
using System;

static class C {
	[CLink] public static extern int32 sprintf(char8* to, char8* format, ...);
	[LinkName("snprintf")] public static extern int32 Put(char8* to, uint size, char8* format, ...);
}
enum Suit { Clubs, Hearts, Spades }

class Program {
	static int Show<T>(char8* to, T a, T b) where T : var { return C.sprintf(to, "%lld/%lld", (int64)a, (int64)b); }

	static int Main() {
		char8[200] room = default;
		char8* at = &room;
		StringView Text() => StringView(at);

		if (C.sprintf(at, "plain") != 5 || Text() != "plain") return 1;
		int8 a = -3;
		uint8 b = 200;
		int16 c = -7;
		C.sprintf(at, "%d %d %d %c %d", a, b, c, 'q', true);
		if (Text() != "-3 200 -7 q 1") return 2;
		String s = scope String("abc");
		String none = null;
		C.sprintf(at, "%s-%s-%s-%d", s, "lit", scope String("de").CStr(), none == null);
		if (Text() != "abc-lit-de-1") return 3;
		float half = 0.5f;
		C.sprintf(at, "%.2f %.1f %d %llu", half, 2.25 + 1, Suit.Spades, uint64.MaxValue);
		if (Text() != "0.50 3.2 2 18446744073709551615") return 4;
		C.sprintf(at, "%d %d %d %d %d %d %d %d %d %.1f %.1f %.1f %.1f %.1f %.1f %.1f %.1f %.1f %d", (int32)1, (int32)2, (int32)3, (int32)4,
			(int32)5, (int32)6, (int32)7, (int32)8, (int32)9, 1.5f, 2.5, 3.5, 4.5, 5.5, 6.5, 7.5, 8.5, 9.5, (int32)10);
		if (Text() != "1 2 3 4 5 6 7 8 9 1.5 2.5 3.5 4.5 5.5 6.5 7.5 8.5 9.5 10") return 5;
		if (C.Put(at, 4, "%s", "longer") != 6 || Text() != "lon") return 6;
		if (Show(at, 4, 5) != 3 || Text() != "4/5") return 7;
		return 0;
	}
}
