// expect: 42
// N43: a lambda in a mixin's body is made anew where the mixin is written
// out; an `IHashable` is whatever has a hash; the operator of a plain enum.
using System;
using System.Collections;

class Keyed : IHashable { public int mN; public int GetHashCode() => mN; }
struct Point : IHashable { public int x, y; public int GetHashCode() => x * 100 + y; }
enum Level
{
	Low, High;
	public static operator int(Level l) => l == .Low ? 10 : 20;
}

class Holder
{
	int mBase = 5;
	mixin Add(int n)
	{
		delegate int(int) f = scope (x) => x + n + mBase;
		f(1)
	}
	public int Go() { int n = 100; return Add!(n) + Add!(1); }
}

class Program
{
	static int Twice(delegate int(int) f) => f(f(1));

	static mixin Held<T>(T v)
	{
		delegate T() f = scope () => v;
		f()
	}

	static mixin Drop(var l, int over)
	{
		l.RemoveAll(scope (x) => x > over);
	}

	static mixin Both(int n)
	{
		Twice(scope (x) => x * Held!(n))
	}

	static mixin Each(int n, ref int sum)
	{
		for (let i in 0..<n)
		{
			delegate int() g = scope () => i * n;
			sum += g();
		}
	}

	static int Hash(IHashable h) => h.GetHashCode();
	static int Number(int n) => n;
	static int Given() { return Level.High; }

	static int Main()
	{
		int bad = 0;
		void Want(int have, int want, int line = Compiler.CallerLineNum)
		{
			if (have != want) { Console.WriteLine("line {}: {} and not {}", line, have, want); bad++; }
		}
		Want(scope Holder().Go(), 106 + 7);
		Want(Held!(4), 4);
		Want(Held!("four").Length, 4);
		Want((int)(Held!(2.5f) * 2), 5);
		Want(Both!(3), 9);
		Want(Both!(5), 25);
		let l = scope List<int>() { 1, 5, 9, 7 };
		Drop!(l, 8); Want(l.Count, 3);
		Drop!(l, 1); Want(l.Count, 1);
		int sum = 0;
		Each!(3, ref sum); Each!(4, ref sum);
		Want(sum, 9 + 24);

		Want(Hash(scope Keyed() { mN = 7 }), 7);
		Want(Hash(Point() { x = 3, y = 4 }), 304);
		Want(Hash("abc"), "abc".GetHashCode());
		Want(Hash(5), 5);
		List<IHashable> all = scope .();
		all.Add("a"); all.Add(scope Keyed() { mN = 9 });
		int n = 0;
		for (IHashable h in all) n += h == null ? 100 : 1;
		Want(n, 2); Want(all[1].GetHashCode(), 9);
		IHashable none = null; Want(none == null ? 1 : 0, 1);

		int high = Level.High; Want(high, 20);
		Want(Number(Level.Low), 10); Want(Given(), 20); Want((int)Level.Low, 10);
		return bad == 0 ? 42 : 1;
	}
}
