// N38: `Main(String[] args)`, and an `int` as the exit status. Run with the
// arguments `one`, `2 x` and ``: gives 43.
using System;

class Program
{
	static int Main(String[] args)
	{
		if (args.Count != 3) return 1;
		if (args[0] != "one" || args[1] != "2 x" || !args[2].IsEmpty) return 2;
		int sum = 40;
		for (let a in args) if (a.Length > 0) sum++;
		return sum + 1;
	}
}
