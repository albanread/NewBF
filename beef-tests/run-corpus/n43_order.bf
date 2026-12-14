// expect: 42
// N43: what is left of `=` and `op=` comes before what is right of it.
using System;

class Cell
{
	public int mV;
	String mLog;
	public this(String log) { mLog = log; }
	public int this[int i] { get { mLog.AppendF("g{}", i); return i; } set { mLog.AppendF("s{}={}", i, value); } }
	public Cell Me() { mLog.Append("M"); return this; }
	public int P { get { mLog.Append("g"); return mV; } set { mLog.Append("s"); mV = value; } }
}

class Program
{
	static String sLog = new String() ~ delete _;
	static int[] sA = new int[4] ~ delete _;
	static int N(String s, int a) { sLog.Append(s); return a; }
	static int[] A() { sLog.Append("A"); return sA; }
	static int sBad = 0;
	static void Is(String want) { if (sLog != want) { Console.WriteLine("{} and no {}", sLog, want); sBad++; } sLog.Clear(); }

	static int Main()
	{
		int[3] a = .(5, 6, 7);
		int i = 1;
		a[i] += i++;
		if (a[1] != 7 || a[2] != 7 || i != 2) sBad++;
		int[] b = scope .(5, 6, 7);
		i = 0;
		b[i] -= ++i;
		if (b[0] != 4 || b[1] != 6) sBad++;
		A()[N("i", 1)] = N("r", 2); Is("Air");
		A()[N("i", 1)] += N("r", 2); Is("Air");
		let c = scope Cell(sLog);
		c[N("i", 1)] = N("r", 2); Is("irs1=2");
		c[N("i", 1)] += N("r", 2); Is("irg1s1=3");
		c.Me().mV = N("r", 2); Is("Mr");
		c.Me().mV += N("r", 2); Is("Mr");
		c.Me().P = N("r", 2); Is("Mrs");
		c.Me().P += N("r", 2); Is("Mrgs");
		int x = 1; x += (x = 5);
		int y = 1; y = y + (y = 5);
		return (x == 10 && y == 6 && c.mV == 4 && sBad == 0) ? 42 : 1;
	}
}
