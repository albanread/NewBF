// A member that is not there, and nothing else wrong.
using System;

class Program
{
	enum E { A, B }

	static void Main()
	{
		String s = scope .("a");
		let n = s.NopeLength; // refuse: `String` has no member `NopeLength`
		Console.WriteLine(n);
		let e = (int)E.C; // refuse: `Program.E` has no member `C`
		Console.WriteLine(e);
	}
}
