// guard: special (guard_corpus.rs `faults_on_other_threads_are_told`)
// N41: what goes wrong on a thread that the program started is reported as it
// is on the main one.
using System;
using System.Threading;

class Thing
{
	public int mValue = 7;
}

class Program
{
	static Thing sThing;
	static int sSum;
	static WaitEvent sGo = new .() ~ delete _;

	static int Deep(int n, int* from)
	{
		int[64] room = .();
		room[n & 63] = n;
		return Deep(n + 1, &room[0]) + room[(n + 1) & 63] + *from;
	}

	static void Run(delegate void() what)
	{
		Thread t = scope Thread(what);
		t.Start(false);
		t.Join();
	}

	static void UseAfterDelete()
	{
		sGo.WaitFor();
		sSum += sThing.mValue;
	}

	static void Test(int which)
	{
		switch (which)
		{
		case 1:
			sThing = new Thing();
			delete sThing;
			sGo.Set(true);
			Run(new => UseAfterDelete);
		case 2:
			int from = 1;
			Run(new () => { sSum = Deep(0, &from); });
		case 3:
			Monitor m = scope .();
			m.Enter();
			Run(new () => { m.Exit(); });
		case 4:
			Thread t = scope Thread(new () => { });
			t.Start(false);
			t.Join();
			t.Start(false);
		case 5:
			// Many at once: one whole report.
			sThing = new Thing();
			delete sThing;
			for (int i < 8)
				new Thread(new => UseAfterDelete).Start();
			Thread.Sleep(20);
			sGo.Set(true);
			Thread.Sleep(10000);
		case 6:
			sThing = new Thing();
			Run(new () => { delete sThing; });
			Run(new () => { delete sThing; });
		case 7:
			Thread t2 = scope Thread(new () => { });
			t2.Start();
		default:
			Run(new () => { Console.WriteLine("ran"); });
		}
	}

	public static int32 Main()
	{
		Test(0);
		Console.WriteLine("end");
		return 0;
	}
}
