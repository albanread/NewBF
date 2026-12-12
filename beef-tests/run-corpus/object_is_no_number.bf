// expect: 0
// N38: an overload that can take the arguments goes before one that cannot:
// `s.Append(".", name)` took `Append(char8*, int)` with the address of `name`
// for the length. `params args` of objects formats them; `Int32` and `int32`
// have one `Type`; a `Type` may be null.
using System;

class Program
{
	static void Say(String outStr, String fmt, params Object[] args)
	{
		outStr.AppendF(fmt, params args);
	}

	static void SaySpan(String outStr, StringView fmt, params Span<Object> args)
	{
		outStr.AppendF(fmt, params args);
	}

	static int Which(Object o)
	{
		let type = o.GetType();
		switch (type)
		{
		case typeof(Int32): return 1;
		case typeof(Float): return 2;
		case typeof(Boolean): return 3;
		case typeof(StringView): return 4;
		default: return 0;
		}
	}

	static int32 Main()
	{
		String name = scope String("field");
		String s = scope String();
		s.Append(".", name);
		if (s != ".field") return 1;

		s.Clear();
		Say(s, "{0}:{1:X}:{2}:{3}", name, 255, 2.5f, null);
		if (s != "field:FF:2.5:null") return 2;
		s.Clear();
		SaySpan(s, "{1}/{0}", (int32)7, true);
		if (s != "true/7") return 3;

		if (Which(scope box (int32)3) != 1 || Which(scope box 1.5f) != 2) return 4;
		if (Which(scope box true) != 3 || Which(scope box StringView("a")) != 4) return 5;

		Type none = null;
		if (none != null) return 6;
		none = typeof(Program);
		if (none == null) return 7;
		return 0;
	}
}
