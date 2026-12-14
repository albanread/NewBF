// expect: 0
// N44: what an interface's static method with a body asks by a bare name, or
// by `Self.`, is each type's own, also where that one is written `I.F`.
using System;

interface IParses
{
	static Self Start(int n);
	static int Step { get; }
	static Self Far(int n) { return Start(n * Step); }
	static Self Near(int n) => Self.Start(n + Self.Step);
}

class Spot : IParses
{
	public int mN;
	static Self IParses.Start(int n) { return new Spot() { mN = n }; }
	static int IParses.Step => 3;
}

struct Dot : IParses
{
	public int mN;
	public static Self Start(int n) => Self() { mN = -n };
	public static int Step => 5;
}

class Program
{
	static T Far<T>(int n) where T : IParses => T.Far(n);
	static T Near<T>(int n) where T : IParses => T.Near(n);

	static int Main()
	{
		let a = Far<Spot>(4); defer delete a;
		let b = Near<Spot>(4); defer delete b;
		if (a.mN != 12 || b.mN != 7) return 1;
		if (Far<Dot>(4).mN != -20 || Near<Dot>(4).mN != -9) return 2;
		return 0;
	}
}
