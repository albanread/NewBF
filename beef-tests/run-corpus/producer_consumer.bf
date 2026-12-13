// expect: 42
// N41: a bounded channel between threads, a fan out and a fan in, a counter for each thread, and a cancel that all see.
using System;
using System.Collections;
using System.Threading;

class Channel<T>
{
	T[] mSlots ~ delete _;
	int mHead, mCount;
	bool mClosed;
	Monitor mLock = new .() ~ delete _;
	WaitEvent mRoom = new .() ~ delete _;
	WaitEvent mItems = new .() ~ delete _;

	public this(int size) { mSlots = new T[size]; }

	public bool Send(T v)
	{
		while (true)
		{
			using (mLock.Enter())
			{
				if (mClosed) return false;
				if (mCount < mSlots.Count)
				{
					mSlots[(mHead + mCount++) % mSlots.Count] = v;
					mItems.Set();
					if (mCount < mSlots.Count) mRoom.Set();
					return true;
				}
			}
			mRoom.WaitFor(2);
		}
	}

	public Result<T> Receive()
	{
		while (true)
		{
			using (mLock.Enter())
			{
				if (mCount > 0)
				{
					T v = mSlots[mHead];
					mHead = (mHead + 1) % mSlots.Count;
					if (--mCount > 0) mItems.Set();
					mRoom.Set();
					return v;
				}
				if (mClosed) return .Err;
			}
			mItems.WaitFor(2);
		}
	}

	public void Close()
	{
		using (mLock.Enter()) mClosed = true;
		mItems.Set();
		mRoom.Set();
	}

	public Enumerator GetEnumerator() => .(this);
	public struct Enumerator : IEnumerator<T>
	{
		Channel<T> mOf;
		public this(Channel<T> of) { mOf = of; }
		public Result<T> GetNext() mut => mOf.Receive();
	}
}

class Program
{
	[ThreadStatic] static int sMine;
	static int sWorkers;

	static bool IsPrime(int n)
	{
		if (n < 2) return false;
		for (int d = 2; d * d <= n; d++) if (n % d == 0) return false;
		return true;
	}

	public static int32 Main()
	{
		int bad = 0;
		Channel<int> numbers = scope .(4);
		Channel<(int n, bool prime)> answers = scope .(3);
		List<Thread> workers = scope .();
		int32 left = 3;
		int counted = 0;
		for (int i < 3)
		{
			Thread t = new .(new [&]() =>
				{
					Interlocked.Increment(ref sWorkers);
					for (let n in numbers)
					{
						sMine++;
						answers.Send((n, IsPrime(n)));
					}
					Interlocked.Add(ref counted, sMine);
					if (Interlocked.Decrement(ref left) == 0) answers.Close();
				});
			workers.Add(t);
			t.Start(false);
		}
		Thread feed = scope .(new [&]() =>
			{
				for (int n in 1...200) numbers.Send(n);
				numbers.Close();
			});
		feed.Start(false);
		int primes = 0, sum = 0, all = 0;
		for (let (n, prime) in answers)
		{
			all++;
			if (prime) { primes++; sum += n; }
		}
		feed.Join();
		for (let t in workers) { t.Join(); delete t; }
		if (all != 200 || primes != 46 || sum != 4227) { Console.WriteLine("{} {} {}", all, primes, sum); bad++; }
		if (counted != 200 || sMine != 0 || sWorkers != 3) bad++;
		if (numbers.Send(1) || answers.Receive() case .Ok) bad++;
		return bad == 0 ? 42 : (.)bad;
	}
}
