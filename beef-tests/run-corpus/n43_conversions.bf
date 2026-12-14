// expect: 42
// N43: a class's own conversions to a number, a struct and an unrelated class
// (a cast to `int` gave its address), and `implicit operator bool` in
// conditions; named arguments beside `params`; `.Err` in one part of `?:`.
using System;

class Money
{
	public int mCents;
	public this(int cents) { mCents = cents; }
	public static explicit operator int(Money m) => m.mCents;
	public static explicit operator float(Money m) => m.mCents / 100.0f;
	public static explicit operator Coins(Money m) => .() { mN = m.mCents };
	public static explicit operator String(Money m) => m.mCents == 0 ? "none" : "some";
	public static implicit operator bool(Money m) => m.mCents > 0;
	public static implicit operator StringView(Money m) => "money";
}

struct Coins
{
	public int mN;
	public static implicit operator bool(Coins c) => c.mN > 2;
	public static explicit operator Money(Coins c) => new Money(c.mN);
}

class Program
{
	static int sAsked;
	static Coins Ask(int n) { sAsked++; return .() { mN = n }; }
	static bool Yes(bool b) => b;

	static int Sum(int a, int b = 2, params int[] r)
	{
		int s = a * 100 + b * 10;
		for (let v in r) s += v;
		return s;
	}
	static int Count(int a = 1, String s = "xy", params Object[] r) => a * 100 + s.Length * 10 + r.Count;

	static int Main()
	{
		let m = scope Money(250);
		if ((int)m != 250 || (int)m + 1 != 251 || (int32)(int)m != 250) return 1;
		if ((float)m != 2.5f || ((Coins)m).mN != 250 || (String)m != "some") return 2;
		StringView v = m;
		if (v != "money") return 3;
		let back = (Money)((Coins)m);
		defer delete back;
		if (back.mCents != 250 || back === m) return 4;

		let none = scope Money(0);
		if (none) return 5;
		if (!m) return 6;
		var c = Ask(0);
		int n = 0;
		while (!c) { c.mN++; n++; }
		if (n != 3 || !Yes(c) || (c ? 1 : 2) != 1 || !(c && m) || (none || !c)) return 7;
		if (!Ask(5) || sAsked != 2) return 8;
		bool b = Ask(1);
		if (b) return 9;

		if (Sum(b: 3, a: 1) != 130 || Sum(a: 4) != 420 || Sum(1, 2, 3, 4) != 127) return 10;
		if (Count(s: "n") != 110 || Count(a: 3) != 320 || Count(3, "", 1, "a") != 302) return 11;

		let r = n == 3 ? Result<int>.Ok(1) : .Err;
		let q = n == 4 ? .Ok(7) : Result<int>.Err;
		if (!(r case .Ok(1)) || !(q case .Err)) return 12;
		if (!String.Equals("ab", "AB", .OrdinalIgnoreCase) || String.Equals("ab", "AB") || String.Equals("ab", null)) return 13;
		return 42;
	}
}
