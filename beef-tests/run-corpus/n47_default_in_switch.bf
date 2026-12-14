// expect: 0
// N47: `case (.)default` of an enum with payloads.
using System;
class Program {
	enum Shape { case Dot; case Line(int len); case Rect(int w, int h); }
	static int C(Shape s) {
		switch (s)
		{
		case (.)default: return 0;
		case .Line: return 3;
		default: return 9;
		}
	}
	public static int32 Main() { Shape d = default; return (int32)C(d); }
}
