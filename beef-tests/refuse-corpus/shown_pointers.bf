using System;

// N42: one body serves every pointer and array: it printed what was at the
// address as text.
class Program
{
	static void Print<T>(T t) { Console.Write($"{t}"); } // refuse: `T` is one pointer or array here and another elsewhere
	public static int Main()
	{
		int h = 1;
		Print(&h);
		Print(scope int[](1));
		return 0;
	}
}
