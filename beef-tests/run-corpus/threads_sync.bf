// expect: 42
// N41: Monitor, WaitEvent and Interlocked.
using System;
using System.Collections;
using System.Threading;

class Pair
{
	public int mA;
	public int mB;
}

/// A queue that some threads fill and others empty.
class Channel
{
	Monitor mLock = new .() ~ delete _;
	WaitEvent mReady = new .() ~ delete _;
	Queue<int> mItems = new .() ~ delete _;
	int mOpen;

	public this(int writers) { mOpen = writers; }

	public void Send(int v)
	{
		using (mLock.Enter())
			mItems.Add(v);
		mReady.Set();
	}

	public void Close()
	{
		using (mLock.Enter())
		{
			if (--mOpen == 0)
				mReady.Set(true);
		}
	}

	public bool Receive(out int v)
	{
		while (true)
		{
			using (mLock.Enter())
			{
				if (!mItems.IsEmpty)
				{
					v = mItems.PopFront();
					if (!mItems.IsEmpty)
						mReady.Set();
					return true;
				}
				if (mOpen == 0)
				{
					v = 0;
					return false;
				}
			}
			mReady.WaitFor();
		}
	}
}

class Program
{
	static int32 sOk;
	static int sLine;
	static int8 sByte;
	static uint16 sShort;
	static int32 sInt;
	static int64 sLong;
	static float sFloat;
	static double sDouble;
	static int sPlain;
	static Pair sPair;
	static bool sFlag;

	static void Check(bool ok, String what)
	{
		sLine++;
		if (ok) { sOk++; } else { Console.WriteLine("{}: {}", sLine, what); }
	}

	static void Together(int n, delegate void() work)
	{
		List<Thread> ts = scope .();
		for (int i < n)
		{
			Thread t = new Thread(new () => { work(); });
			t.Start(false);
			ts.Add(t);
		}
		for (var t in ts)
		{
			t.Join();
			delete t;
		}
	}

	static void Count()
	{
		for (int i < 2000)
		{
			Interlocked.Increment(ref sByte);
			Interlocked.Add(ref sShort, 3);
			Interlocked.Decrement(ref sInt);
			Interlocked.ExchangeAdd(ref sLong, 1L << 33);
			Interlocked.Add(ref sFloat, 0.5f);
			Interlocked.Sub(ref sDouble, 0.25);
			// By comparing and storing.
			int seen = Interlocked.Load(ref sPlain);
			while (true)
			{
				int was = Interlocked.CompareExchange(ref sPlain, seen, seen + 2);
				if (was == seen)
					break;
				seen = was;
			}
		}
	}

	public static int32 Main()
	{
		// What each gives: the new value, or with Exchange… the old one.
		int32 v = 10;
		Check(Interlocked.Add(ref v, 5) == 15 && v == 15, "Add");
		Check(Interlocked.ExchangeAdd(ref v, 5) == 15 && v == 20, "ExchangeAdd");
		Check(Interlocked.Sub(ref v, 4, .Relaxed) == 16, "Sub");
		Check(Interlocked.ExchangeSub(ref v, 4) == 16 && v == 12, "ExchangeSub");
		Check(Interlocked.And(ref v, 6) == 4 && Interlocked.Or(ref v, 3) == 7, "And, Or");
		Check(Interlocked.Xor(ref v, 2) == 5 && Interlocked.ExchangeNand(ref v, 4) == 5 && v == ~4, "Xor, Nand");
		v = -3;
		Check(Interlocked.Max(ref v, 2) == 2 && Interlocked.Min(ref v, -7) == -7, "Max, Min of signed");
		uint8 u = 200;
		Check(Interlocked.Max(ref u, 100) == 200 && Interlocked.ExchangeMin(ref u, 100) == 200 && u == 100, "of unsigned");
		int8 b = 127;
		Check(Interlocked.Increment(ref b) == -128, "a byte wraps");
		Check(Interlocked.Exchange(ref v, 9) == -7 && v == 9, "Exchange");
		Check(Interlocked.CompareExchange(ref v, 8, 1) == 9 && v == 9, "CompareExchange, not stored");
		Check(Interlocked.CompareStore(ref v, 9, 1) && v == 1, "CompareStore");
		float f = 1.5f;
		Check(Interlocked.Add(ref f, 1.0f) == 2.5f && Interlocked.ExchangeSub(ref f, 2.0f) == 2.5f && f == 0.5f, "floats");

		// References, bools and pointers.
		Pair one = scope .();
		Pair two = scope .();
		Check(Interlocked.CompareExchange(ref sPair, null, one) == null && sPair == one, "a reference");
		Check(Interlocked.CompareExchange(ref sPair, null, two) == one && sPair == one, "the first one stays");
		Interlocked.Store(ref sFlag, true);
		Check(Interlocked.Load(ref sFlag, .Acquire), "a bool");
		Interlocked.Fence();

		// From many threads.
		Together(5, scope => Count);
		Check(sByte == (int8)(10000 & 0xFF), "int8");
		Check(sShort == 30000, "uint16");
		Check(sInt == -10000, "int32");
		Check(sLong == (10000L << 33), "int64");
		Check(sFloat == 5000, "float");
		Check(sDouble == -2500, "double");
		Check(sPlain == 20000, "CompareExchange in a loop");

		// The lock keeps the two in step, also when it is taken twice.
		Monitor gate = scope .();
		Pair pair = scope .();
		int broken = 0;
		Together(4, scope [&] () =>
			{
				for (int i < 500)
				{
					using (gate.Enter())
					{
						if (pair.mA != pair.mB)
							broken++;
						pair.mA++;
						using (gate.Enter())
							pair.mB++;
					}
				}
			});
		Check(broken == 0 && pair.mA == 2000 && pair.mB == 2000, "Monitor");

		// Trying for it while another thread has it.
		WaitEvent holds = scope .();
		WaitEvent letGo = scope .();
		Thread holder = scope .(new () =>
			{
				gate.Enter();
				holds.Set();
				letGo.WaitFor();
				gate.Exit();
			});
		holder.Start(false);
		holds.WaitFor();
		Check(!gate.TryEnter() && !gate.TryEnter(3), "TryEnter while it is held");
		letGo.Set();
		Check(gate.TryEnter(10000), "TryEnter when it is given up");
		gate.Exit();
		holder.Join();

		// An event lets one through, or all until it is reset.
		WaitEvent e = scope .();
		Check(!e.WaitFor(2), "not set");
		e.Set();
		Check(e.WaitFor(0) && !e.WaitFor(0), "one");
		e.Set(true);
		Check(e.WaitFor(0) && e.WaitFor(0), "all");
		e.Reset();
		Check(!e.WaitFor(0) && scope WaitEvent(true).WaitFor(0), "reset, and set from the start");

		// Two threads send, three receive.
		Channel channel = scope .(2);
		int total = 0;
		int received = 0;
		List<Thread> ts = scope .();
		for (int w < 2)
		{
			ts.Add(new Thread(new () =>
				{
					for (int i = 1; i <= 500; i++)
						channel.Send(i + w * 1000);
					channel.Close();
				}));
		}
		for (int r < 3)
		{
			ts.Add(new Thread(new [&] () =>
				{
					int got = 0;
					int n = 0;
					while (channel.Receive(var item))
					{
						got += item;
						n++;
					}
					Interlocked.Add(ref total, got);
					Interlocked.Add(ref received, n);
				}));
		}
		for (var t in ts)
			t.Start(false);
		for (var t in ts)
		{
			t.Join();
			delete t;
		}
		Check(received == 1000 && total == 2 * 125250 + 500000, "the channel");
		return sOk == sLine ? 42 : sOk;
	}
}
