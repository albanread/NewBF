// expect: 42
// N41: a pool of worker threads with a queue of jobs, futures for results, and a clean stop.
using System;
using System.Collections;
using System.Threading;

namespace Pools
{
	class Future<T>
	{
		T mValue;
		Monitor mLock = new .() ~ delete _;
		WaitEvent mDone = new .() ~ delete _;
		bool mSet;

		public void Set(T value)
		{
			using (mLock.Enter())
			{
				mValue = value;
				mSet = true;
			}
			mDone.Set(true);
		}

		public Result<T> Wait(int ms = -1)
		{
			if (!mDone.WaitFor(ms))
				return .Err;
			using (mLock.Enter())
				return mSet ? .Ok(mValue) : .Err;
		}
	}

	class WorkerPool
	{
		typealias Job = delegate void();
		List<Thread> mThreads = new .() ~ DeleteContainerAndItems!(_);
		Queue<Job> mJobs = new .() ~ delete _;
		Monitor mLock = new .() ~ delete _;
		WaitEvent mWork = new .() ~ delete _;
		bool mStopping;
		int32 mDone;

		public int Done { get { return Interlocked.Load(ref mDone); } }

		public this(int threads)
		{
			for (int i < threads)
			{
				Thread t = new Thread(new () => { Work(); });
				mThreads.Add(t);
				t.Start(false);
			}
		}

		public ~this()
		{
			using (mLock.Enter())
				mStopping = true;
			mWork.Set(true);
			for (let t in mThreads)
				t.Join();
		}

		public Future<T> Submit<T>(delegate T() work)
		{
			Future<T> f = new .();
			using (mLock.Enter())
				mJobs.Add(new () =>
					{
						f.Set(work());
						delete work;
					});
			mWork.Set();
			return f;
		}

		Job Take()
		{
			using (mLock.Enter())
				return mJobs.Count > 0 ? mJobs.PopFront() : null;
		}

		void Work()
		{
			while (true)
			{
				Job job = Take();
				if (job != null)
				{
					job();
					delete job;
					Interlocked.Increment(ref mDone);
					continue;
				}
				using (mLock.Enter())
					if (mStopping && mJobs.Count == 0)
						return;
				mWork.WaitFor(5);
			}
		}
	}

	class Program
	{
		static int Collatz(int from)
		{
			int n = from, steps = 0;
			while (n != 1)
			{
				n = (n % 2 == 0) ? n / 2 : 3 * n + 1;
				steps++;
			}
			return steps;
		}

		public static int32 Main()
		{
			int bad = 0;
			WorkerPool pool = new .(4);
			List<Future<int>> all = scope .();
			for (int i in 1...60)
				all.Add(pool.Submit<int>(new () => Collatz(i)));
			Future<bool> last = pool.Submit<bool>(new () => Collatz(27) == 111);
			int sum = 0;
			for (let f in all)
			{
				sum += f.Wait().Value;
				delete f;
			}
			int want = 0;
			for (int i in 1...60)
				want += Collatz(i);
			if (sum != want)
				bad++;
			if (!(last.Wait(5000) case .Ok(true)))
				bad++;
			delete last;
			delete pool;
			Future<int> never = scope .();
			if (never.Wait(10) case .Ok)
				bad++;
			return bad == 0 ? 42 : (.)bad;
		}
	}
}
