// expect: 42
// N43: an enum's conversion without a body is its number; `.Err(let e)` of a
// `Result<T>`; the fields of a struct that has only static ones; one `case`
// with a pattern for each half of a pair.
using System;
using System.Reflection;

enum Mode
{
	public static implicit operator int(Self self);
	case Off;
	case On;
	case Both;
}

[Reflect(.All)]
struct Limits
{
	public static int sLow = 3;
	public const int cHigh = 9;
}

class Program
{
	static int Of(Result<int> r)
	{
		switch (r)
		{
		case .Ok(let v): return v;
		case .Err(let e): return -1;
		}
	}

	static int Main()
	{
		bool ok = true;
		Mode m = .Both;
		int n = m;
		uint u = (uint)m;
		ok &= n == 2 && u == 2;
		ok &= Of(7) == 7 && Of(.Err) == -1;
		let names = scope String();
		for (let f in typeof(Limits).GetFields())
			names.AppendF("{} ", f.Name);
		ok &= names == "sLow cHigh ";
		ok &= 5.ToString(.. scope .(), "X2", null) == "05" && (2.5).ToString(.. scope .(), "0.00", null) == "2.50";
		return ok ? 42 : 1;
	}
}
