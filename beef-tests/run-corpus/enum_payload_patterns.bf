// expect: 0
// N28: payload-enum switch patterns: `out` arguments, value arguments
// (`.B(123)`), `(.)default`, nested patterns, positional bindings, and the
// upstream layout (payload, then the discriminant in its tail padding).
using System;

class Program {
	enum Shape { case Dot; case Line(int len); case Rect(int w, int h); }
	enum Holder { case Empty; case One(Shape s); }

	static int Area(Shape s) {
		int w = 0;
		int h = 0;
		switch (s)
		{
		case .Dot:
		case .Line(out w):
		case .Rect(out w, out h):
		}
		return w * (h == 0 ? 1 : h);
	}

	static int Classify(Shape s) {
		switch (s)
		{
		case (.)default: return 0;
		case .Line(100): return 1;
		case .Line(123): return 2;
		case .Line: return 3;
		case .Rect(2, let h): return 10 + h;
		default: return 9;
		}
	}

	public static int32 Main() {
		int32 bad = 0;
		if (Area(.Rect(3, 4)) != 12) { bad |= 1; }
		if (Area(.Line(7)) != 7) { bad |= 2; }
		if (Area(.Dot) != 0) { bad |= 4; }

		Shape d = default;
		if (Classify(d) != 0) { bad |= 8; }
		if (Classify(.Line(100)) != 1 || Classify(.Line(123)) != 2 || Classify(.Line(5)) != 3) { bad |= 16; }
		if (Classify(.Rect(2, 5)) != 15 || Classify(.Rect(3, 5)) != 9) { bad |= 32; }

		int a = 0;
		int b = 0;
		Holder ho = .One(.Rect(5, 6));
		switch (ho)
		{
		case .One(let inner):
			if (!(inner case .Rect(out a, out b))) { bad |= 64; }
		default:
		}
		if (a != 5 || b != 6) { bad |= 128; }
		switch (ho)
		{
		case .One(.Rect(out a, let hh)):
			if (a != 5 || hh != 6) { bad |= 256; }
		default: bad |= 256;
		}
		if (!(ho case .One(.Rect(5, _))) || (ho case .One(.Line))) { bad |= 512; }

		if (sizeof(Shape) != sizeof(int) * 2 + 1 || strideof(Shape) != 24) { bad |= 1024; }
		if (sizeof(Holder) != sizeof(int) * 2 + 1 + 1) { bad |= 2048; }
		return bad;
	}
}
