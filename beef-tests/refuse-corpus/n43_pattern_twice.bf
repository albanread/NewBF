// N43: a name that two patterns of one `case` bind.
using System;

enum Value { case None; case Number(double v); case Bad(StringView w); }

class Program
{
	static int Of(Value a, Value b)
	{
		switch ((a, b))
		{
		case (.Bad(let w), ?), (?, .Bad(let w)): return w.Length; // refuse: `w` is bound by more than one of the patterns
		case (.Number(let x), ?): return (int)x;
		default: return 0;
		}
	}

	static int Main() => Of(.None, .None);
}
