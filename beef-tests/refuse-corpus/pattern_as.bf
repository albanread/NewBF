using System;

// N40: it compiled, and was false.
class Program
{
	static int Main()
	{
		Object o = scope box 5;
		if (o case let i as int) return i; // refuse: a pattern has no `as`: write `if (let i = o as int?)`
		switch (o)
		{
		case let s as String: return 1; // refuse: a pattern has no `as`
		default:
		}
		return 0;
	}
}
