// expect: 42
// N41: numbers with units checked at compile time, parsed from text, ranges, generic maths with operator constraints, and comptime tables.
using System;
using System.Collections;

struct Metres { public const double cIn = 1; public const String cName = "m"; }

struct Quantity<TUnit> where TUnit : struct
{
	double mV;
	public double Value => mV;
	public this(double v) { mV = v; }
	public static Self operator+(Self a, Self b) => .(a.mV + b.mV);
	public static Self operator-(Self a) => .(-a.mV);
	public static Self operator*(Self a, double f) => .(a.mV * f);
	public static double operator/(Self a, Self b) => a.mV / b.mV;
	public static int operator<=>(Self a, Self b) => a.mV <=> b.mV;
	public static explicit operator double(Self a) => a.mV;
}

struct Seconds;

typealias Length = Quantity<Metres>;
typealias Time = Quantity<Seconds>;

static
{
	public static Length Km(double v) => .(v * 1000);
	public static T Sum<T>(params Span<T> vs) where T : operator T + T
	{
		T s = default;
		for (let v in vs) s = s + v;
		return s;
	}
	public static T Clamp2<T>(T v, T lo, T hi) where int : operator T <=> T
	{
		if ((v <=> lo) < 0) return lo;
		return (v <=> hi) > 0 ? hi : v;
	}
}

class Squares
{
	public const int cCount = 12;
	public static int32[cCount] sTable = Make();
	[Comptime(ConstEval=true)]
	static int32[cCount] Make()
	{
		int32[cCount] t = default;
		for (int32 i < cCount) t[i] = i * i;
		return t;
	}
	public static int32 Root(int32 n)
	{
		for (let s in sTable) if (s > n) return (int32)@s.Index - 1;
		return -1;
	}
}

class Program
{
	static Result<Length> ParseLength(StringView s)
	{
		(StringView name, double by)[?] units = .(("km", 1000), ("cm", 0.01), ("mm", 0.001), ("m", 1));
		for (let (name, by) in units)
			if (s.EndsWith(name))
			{
				StringView n = s.Substring(0, s.Length - name.Length);
				n.Trim();
				return Length(Try!(double.Parse(n)) * by);
			}
		return .Err;
	}

	public static int32 Main()
	{
		int bad = 0;
		Length a = Km(1.5), b = .(250);
		if ((a + b).Value != 1750 || a / b != 6 || (double)(-b) != -250 || !(b < a) || a * 2 <= a) bad++;
		Time t = Time(3) + Time(4);
		if (t.Value != 7) bad++;
		if (Sum(1, 2, 3) != 6 || Sum<Length>(a, b, b).Value != 2000 || Sum(0.5f, 0.25f) != 0.75f) bad++;
		if (Clamp2(5, 1, 3) != 3 || Clamp2(a, b, Km(1)).Value != 1000 || Clamp2("m", "a", "z") != "m") bad++;
		if (!(ParseLength("2.5 km") case .Ok(let l)) || l.Value != 2500) bad++;
		if (Math.Abs(ParseLength("30cm").Value.Value - 0.3) > 1e-12 || ParseLength("x m") case .Ok || ParseLength("4") case .Ok) bad++;
		if (Squares.Root(50) != 7 || Squares.Root(121) != -1 || Squares.sTable[11] != 121) bad++;
		let range = 3..<9;
		if (range.Length != 6 || !range.Contains(8) || range.Contains(9) || (2...4).End != 4) bad++;
		return bad == 0 ? 42 : (.)bad;
	}
}
