// expect: 0
// N37: `static this()` runs before `Main` (it never ran), after the static
// fields' initializers; at the end `static ~this()`, then the static fields'
// `~ …` (neither ran: they are seen here by their prints).
using System;

class Told { public ~this() { Console.WriteLine("~Told"); } }
class Stat
{
	public static int sCount;
	public static int sBase = 5;
	public static int sNext => ++sCount;
	public static Told sTold = new Told() ~ delete _;
	public static Told sLate ~ delete _;
	static this() { sCount = sBase * 20; }
	static ~this() { Console.WriteLine("static ~this"); }
}
class Gen<T> { public static int sN; static this() { sN = 7; } }
struct Val { public static int sV = 1; public static this() { sV += 1; } }

class Program
{
	static int32 sBad = 0;
	static void T(StringView n, bool ok) { if (ok) return; sBad++; Console.WriteLine("BAD {}", n); }

	static int32 Main()
	{
		T("count", Stat.sNext == 101 && Stat.sNext == 102);
		T("others", Gen<int>.sN == 7 && Val.sV == 2);
		Stat.sLate = new Told();
		return sBad;
	}
}
