// expect: 42
// N41: System.Threading.Thread as upstream's: what runs, how it is waited for,
// who deletes it, and what each thread has for itself.
using System;
using System.Collections;
using System.Threading;

struct Tally
{
	public int mCalls;
	public int32 mLast;
}

class Job
{
	public int mFrom;
	public int mTo;
	public int mSum;
}

class Program
{
	static int32 sOk;
	static int sLine;
	[ThreadStatic] static int sMine = 5;
	[ThreadStatic] static Tally sTally;
	static int32 sDeleted;
	static bool sTargetDone;
	static int32 sWaitersDone;

	static void Check(bool ok, String what)
	{
		sLine++;
		if (ok) { sOk++; } else { Console.WriteLine("{}: {}", sLine, what); }
	}

	static void Work()
	{
		sMine++;
		sTally.mCalls += 2;
		sTally.mLast = (int32)sMine;
		if (sMine == 6 && sTally.mCalls == 2 && sTally.mLast == 6)
			Interlocked.Increment(ref sDeleted);
	}

	static void AddUp(Object o)
	{
		Job job = (Job)o;
		for (int i = job.mFrom; i < job.mTo; i++)
			job.mSum += i;
	}

	// Upstream's Threads.bf.
	static void ConcurrentJoins()
	{
		WaitEvent release = scope .();
		Thread target = scope .(new () =>
			{
				release.WaitFor();
				sTargetDone = true;
			});
		target.Start(false);
		Check(target.IsAlive, "alive while it waits");
		Check(!target.Join(0), "a poll of a running thread");

		List<Thread> waiters = scope .();
		for (int i < 6)
		{
			int kind = i % 3;
			Thread waiter = new .(new () =>
				{
					bool finished = false;
					if (kind == 0)
					{
						for (int pollIdx < 10000)
						{
							if (target.Join(0))
							{
								finished = true;
								break;
							}
							Thread.Sleep(1);
						}
					}
					else if (kind == 1)
						finished = target.Join(10000);
					else
						finished = target.Join(-1);
					if ((finished) && (sTargetDone))
						Interlocked.Increment(ref sWaitersDone);
				});
			waiter.Start(false);
			waiters.Add(waiter);
		}
		Thread.Sleep(5);
		release.Set();
		for (var waiter in waiters)
		{
			waiter.Join();
			delete waiter;
		}
		Check(sWaitersDone == 6, "every waiter saw it finish");
		Check(!target.IsAlive, "done");
		Check(target.Join(0), "and stays so");
	}

	public static int32 Main()
	{
		// Methods and lambdas.
		for (int i < 3)
		{
			Thread t = scope Thread(new => Work);
			t.Start(false);
			t.Join();
		}
		Check(sDeleted == 3, "each thread has its own statics");
		sMine = 100;
		Check(sMine == 100 && sTally.mCalls == 0, "the main thread's are its own too");

		// Jobs by parameter.
		List<Thread> threads = scope .();
		Job[] jobs = scope Job[4];
		for (int i < 4)
		{
			jobs[i] = new Job();
			jobs[i].mFrom = i * 250;
			jobs[i].mTo = (i + 1) * 250;
			Thread t = new Thread(new => AddUp);
			threads.Add(t);
			t.Start(jobs[i], false);
		}
		int sum = 0;
		for (int i < 4)
		{
			threads[i].Join();
			delete threads[i];
			sum += jobs[i].mSum;
			delete jobs[i];
		}
		Check(sum == 499500, "jobs");
		ConcurrentJoins();

		// One that deletes itself, as `Start()` leaves it to.
		WaitEvent done = scope .();
		new Thread(new () => { done.Set(); }).Start();
		Check(done.WaitFor(10000), "a thread of its own");

		// Names, numbers and the current thread.
		Thread self = Thread.CurrentThread;
		Check(self == Thread.CurrentThread && self.Id == Thread.CurrentThreadId && self.IsAlive, "the main thread");
		int other = 0;
		Thread seen = null;
		Thread named = scope Thread(new [&] () => { other = Thread.CurrentThreadId; seen = Thread.CurrentThread; });
		named.SetName("worker");
		String name = scope .();
		named.GetName(name);
		Check(name == "worker" && !named.IsAlive, "a name");
		named.Start(false);
		named.Join();
		Check(other == named.Id && other != self.Id, "its number");
		Check(seen == named, "its object");
		named.SetJoinOnDelete(true);

		// A thread left running when Main returns is waited for.
		new Thread(new () => { Thread.Sleep(5); Work(); }).Start();
		return sOk == sLine ? 42 : sOk;
	}
}
