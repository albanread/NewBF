// N43: what is made of a `T?`, what a String is not made of, names that are
// none, and what a text cannot hold.
using System;

enum Pair { case None; case Two(int a, int b); }

class Program
{
	static void Minus(int? n)
	{
		int a = n + 1; // refuse: cannot convert `int?` to `int`
		Console.WriteLine(-n); // refuse: no `-` takes `int?`
	}

	static void Texts()
	{
		let a = scope String(true); // refuse: no `String` takes (bool)
		let b = scope String(null); // refuse: `null` may be a `String` or a `char8*` here
		let c = scope String(1, 2); // refuse: no `String` takes (int, int)
		Console.WriteLine($"\q{1}"); // refuse: `\q` stands for no character
	}

	static int Of(Pair p)
	{
		Console.WriteLine(nameof(Nope)); // refuse: there is nothing here that is named `Nope`
		Console.WriteLine(nameof(Program.Nope)); // refuse: `Program` has no member `Nope`
		if (p case .Two(let x, let x)) return x; // refuse: this pattern binds `x` twice
		return 0;
	}

	static int Main() => Of(.None);
}
