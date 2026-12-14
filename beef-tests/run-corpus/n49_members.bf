// expect: 42
// N49: around types, members, cases, bases, parameters, and in an expression.
using System;
#if NO
using Nowhere;
#endif
interface IOne { int One(); }
#if NO
class Two : IOne { }
#else
class Two
#if DEBUG
	: IOne
#endif
{
	public int mA
#if DEBUG
		= 20
#endif
		;
#if DEBUG
	public int One() => mA;
#else
	public int One() => mA
#endif
}
#endif
enum Kind
{
	case First;
#if NO
	case Gone;
#endif
	case Last;
}
class Program
{
	static int Add(int a
#if DEBUG
		, int b = 2
#endif
		) => a
#if DEBUG
		+ b
#endif
		;
	public static int32 Main()
	{
		IOne t = scope Two();
		int[?] all = .(1, 2,
#if NO
			100,
#endif
			4);
		return (int32)(t.One() + Add(all.Count * 4) + (int)Kind.Last * 5 + all[2] - 1);
	}
}
