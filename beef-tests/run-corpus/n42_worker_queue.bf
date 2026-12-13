// expect: 42
// N42: jobs handed to threads, and their results gathered.
using System;
using System.Collections;
using System.Threading;

namespace WorkerQueue;

/// Runs jobs on a few threads; Finish waits for all of them.
class Pool
{
    typealias Job = delegate void(int worker);

    Monitor mMonitor = new .() ~ delete _;
    WaitEvent mIdle = new .(true) ~ delete _;
    Queue<Job> mJobs = new .() ~ DeleteContainerAndItems!(_);
    List<Thread> mThreads = new .() ~ DeleteContainerAndItems!(_);
    int mPending;
    bool mStop;
    public int[] mDone ~ delete _;

    public this(int count)
    {
        mDone = new .[count];
        for (int i < count)
        {
            let thread = new Thread(new () => Run(i));
            mThreads.Add(thread);
            thread.Start(false);
        }
    }

    public ~this()
    {
        using (mMonitor.Enter())
            mStop = true;
        for (let t in mThreads)
            t.Join();
    }

    public void Add(Job job)
    {
        using (mMonitor.Enter())
        {
            mJobs.Add(job);
            mPending++;
            mIdle.Reset();
        }
    }

    void Run(int index)
    {
        while (true)
        {
            Job job = null;
            using (mMonitor.Enter())
            {
                if (mJobs.Count > 0)
                    job = mJobs.PopFront();
                else if (mStop)
                    return;
            }
            if (job == null)
            {
                Thread.Sleep(1);
                continue;
            }
            job(index);
            delete job;
            using (mMonitor.Enter())
            {
                mDone[index]++;
                if (--mPending == 0)
                    mIdle.Set(true);
            }
        }
    }

    public void Finish()
    {
        mIdle.WaitFor();
    }
}

static
{
    static int64 sSum;
    static int32 sPrimes;

    static bool IsPrime(int n)
    {
        if (n < 2)
            return false;
        for (int d = 2; d * d <= n; d++)
            if (n % d == 0)
                return false;
        return true;
    }
}

class Program
{
    static int Main()
    {
        int[] perBlock = scope .[20];
        {
            let pool = scope Pool(4);
            for (int block < 20)
            {
                pool.Add(new (worker) =>
                    {
                        int found = 0;
                        for (int n in (block * 500)..<((block + 1) * 500))
                        {
                            if (!IsPrime(n))
                                continue;
                            found++;
                            Interlocked.Add(ref sSum, n);
                        }
                        perBlock[block] = found;
                        Interlocked.Add(ref sPrimes, (int32)found);
                    });
            }
            pool.Finish();
            int total = 0;
            for (let d in pool.mDone)
                total += d;
            Seen.Line(scope $"{total} jobs done");
        }
        Seen.Line(scope $"{sPrimes} primes below 10000, sum {sSum}");
        Seen.Line(scope $"first block {perBlock[0]}, last block {perBlock[^1]}");
        return Seen.Done(
            "20 jobs done\n" +
            "1229 primes below 10000, sum 5736396\n" +
            "first block 95, last block 52\n");
    }
}

/// Keeps the lines written, and at the end compares them with what they should be.
static class Seen {
    static String sText = new String() ~ delete _;
    public static void Line(StringView s) { sText.Append(s); sText.Append('\n'); }
    public static void Line() { sText.Append('\n'); }
    public static void Add(StringView s) { sText.Append(s); }
    public static void Line(int n) { sText.AppendF("{}\n", n); }
    public static int Done(StringView want) {
        if (sText == want) return 42;
        Console.WriteLine("got:");
        Console.WriteLine(sText);
        return 1;
    }
}
