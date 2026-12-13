using System;

// N41: two characters may be compared or subtracted, and nothing else.
class Program
{
	static int32 Main()
	{
		String s = "ab";
		int32 n = 700;
		int32 a = n + s[0] + s[1]; // refuse: `+` takes no two characters (`char8`)
		let b = s[0] * s[1]; // refuse: `*` takes no two characters (`char8`)
		int c = s[1] - s[0] + (int)s[0] + (int)s[1];
		return a + (int32)c;
	}
}
