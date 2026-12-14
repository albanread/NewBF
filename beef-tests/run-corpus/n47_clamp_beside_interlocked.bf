// expect: 13
// N47: `Math.Clamp` in a program that names `Interlocked`.
using System;
using System.Threading;
class Program
{
	static int Big<T>(T a, T b) where T : IInteger { return (int)Math.Max(a, b); }
	public static int32 Main()
	{
		Interlocked.Fence();
		int32 a = 3, b = 9; float f = 2, g = 4;
		return (int32)(Math.Max(a, b) + (int)Math.Clamp(f, g, 5f));
	}
}
