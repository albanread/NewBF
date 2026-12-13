using System;

// N42: a character literal holds one character, and a fixed-size array has no
// indexer for a range.
class Program
{
	static int Main()
	{
		char8 c = 'RS'; // refuse: too many characters in a character literal
		int[4] n = .(1, 2, 3, 4);
		let part = n[1...2]; // refuse: a fixed-size array has no indexer for a range
		return (int)c;
	}
}
