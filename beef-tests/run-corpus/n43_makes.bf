// expect: 42
// N43: an enum's operators that make one of something else are called, where
// the value is given, returned, passed, held or compared, and by a cast. (A
// text stood there by its address, and a number by itself.)
using System;
using System.Collections;

namespace Makes;

struct Point { public int x = 3; }

enum Flag : int32
{
	case Off;
	case On;

	public static operator Flag(bool b) { return b ? On : Off; }
	public static operator bool(Flag f) { return f == .On; }
}

enum Size : uint8
{
	Small, Middle, Large;

	public static implicit operator Size(float a) => a > 5 ? .Large : a > 1 ? .Middle : .Small;
	public static Size operator implicit(StringView s) => s == "large" ? .Large : s == "middle" ? .Middle : .Small;
	public static operator Size(Point p) => (Size)(p.x - 1);
	public static explicit operator Size(int[] all) => all.Count > 1 ? .Middle : .Small;
}

class Shirt
{
	public Size mSize;
	public this(Size s) { mSize = s; }
}

class Program
{
	static int sBad;
	static void Is(Size have, Size want, int line = Compiler.CallerLineNum)
	{
		if (have == want) return;
		Console.WriteLine("line {}: {} and not {}", line, have, want);
		sBad++;
	}

	static Flag Negate(bool b) => !b;
	static Size Read(StringView s) { return s; }

	static int Main()
	{
		Flag f = true;
		if ((int)f != 1 || (int)Negate(true) != 0 || (int)(Flag)(3 > 2) != 1) sBad++;
		if (f) { f = false; }
		if (f) sBad++;

		Size s = "large";
		Is(s, .Large);
		s = 3.0f;
		Is(s, .Middle);
		Is("middle", .Middle);
		Is(Point(), .Large);
		Is(Read("large"), .Large);
		Is((Size)"large", .Large);
		Is((Size)(scope int[](1, 2)), .Middle);
		Is((Size)1, .Middle);
		Size[2] two = .("middle", 9f);
		Is(two[0], .Middle);
		Is(two[1], .Large);
		let list = scope List<Size>();
		list.Add("large");
		Is(list[0], .Large);
		let table = scope Dictionary<int, Size>();
		table[1] = "middle";
		Is(table[1], .Middle);
		let shirt = scope Shirt("large");
		Is(shirt.mSize, .Large);
		shirt.mSize = "middle";
		Is(shirt.mSize, .Middle);
		bool yes = sBad == 0;
		Size which = yes ? "large" : .Small;
		Is(which, .Large);
		which = yes ? "middle" : "large";
		Is(which, .Middle);
		(Size a, int b) pair = ("large", 2);
		Is(pair.a, .Large);
		if (!(which == "middle") || which != "middle") sBad++;
		return sBad == 0 ? 42 : 1;
	}
}
