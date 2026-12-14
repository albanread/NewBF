// N43: what is wrong with a `.Name`, with the parts of a pattern,
// and with characters of more than one byte.
using System;

struct Coin : this(int c) { public static Coin Of(int c) => .(c); public Coin Twice() => .(c * 2); }

class Program
{
	static Result<(int a, int b)> Pair() => .Ok((1, 2));

	static int Main()
	{
		Coin a = .Of(2).Twice(); // refuse: nothing here says of what type `.Of(2)` is
		if (Pair() case .Ok(let (x, y))) return 1; // refuse: in a pattern each part has its own `let`: write `(let x, let y)`
		char8 e = 'é'; // refuse: the character 'é' does not fit in `char8`
		bool has = "né".Contains('é'); // refuse: no `Contains` takes (char16)
		String s = scope .();
		s.Append(1, 2); // refuse: no `Append` takes (int, int)
		return 42;
	}
}
