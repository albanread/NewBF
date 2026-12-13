// expect: 42
// N42: makers and takers on threads, with a few places between them.
using System;
using System.Collections;
using System.Diagnostics;
using System.Threading;

namespace Flow;

/// Holds a few items between those who make them and those who take them.
class Channel<T>
{
    T[] mItems ~ delete _;
    int mFirst;
    int mCount;
    bool mClosed;
    Monitor mLock = new .() ~ delete _;
    WaitEvent mHasItems = new .() ~ delete _;
    WaitEvent mHasRoom = new .(true) ~ delete _;

    public int Most { get; private set; }

    public this(int size) { mItems = new T[size]; }

    public void Send(T item)
    {
        while (true)
        {
            mHasRoom.WaitFor();
            using (mLock.Enter())
            {
                if (mCount < mItems.Count)
                {
                    mItems[(mFirst + mCount++) % mItems.Count] = item;
                    Most = Math.Max(Most, mCount);
                    mHasItems.Set();
                    if (mCount < mItems.Count)
                        mHasRoom.Set();
                    return;
                }
            }
        }
    }

    public bool Receive(out T item)
    {
        while (true)
        {
            using (mLock.Enter())
            {
                if (mCount > 0)
                {
                    item = mItems[mFirst];
                    mFirst = (mFirst + 1) % mItems.Count;
                    mCount--;
                    mHasRoom.Set();
                    if (mCount > 0 || mClosed)
                        mHasItems.Set();
                    return true;
                }
                if (mClosed)
                {
                    mHasItems.Set();
                    item = default;
                    return false;
                }
            }
            mHasItems.WaitFor();
        }
    }

    public void Close()
    {
        using (mLock.Enter())
            mClosed = true;
        mHasItems.Set();
    }
}

struct Job
{
    public int mId;
    public int64 mValue;
}

class Program
{
    const int cMakers = 3;
    const int cTakers = 2;
    const int cEach = 200;

    static int32 sMakersLeft = cMakers;
    static int64 sTotal;

    static void Make(Channel<Job> to, int maker)
    {
        for (int i < cEach)
            to.Send(.() { mId = maker * 1000 + i, mValue = (maker + 1) * i });
        if (Interlocked.Decrement(ref sMakersLeft) == 0)
            to.Close();
    }

    static int Main()
    {
        let channel = scope Channel<Job>(8);
        let threads = scope List<Thread>();
        for (int i < cMakers)
            threads.Add(new Thread(new () => Make(channel, i)));
        int[] taken = scope .[cTakers];
        for (int i < cTakers)
        {
            threads.Add(new Thread(new () =>
                {
                    int last = -1;
                    while (channel.Receive(let job))
                    {
                        Interlocked.Add(ref sTotal, job.mValue);
                        taken[i]++;
                        last = job.mId;
                    }
                    Runtime.Assert(last >= 0 || taken[i] == 0);
                }));
        }
        for (let t in threads)
            t.Start(false);
        for (let t in threads)
        {
            t.Join();
            delete t;
        }
        int sum = 0;
        for (let n in taken)
            sum += n;
        Seen.Line(scope $"{sum} jobs of {cMakers * cEach}, total {sTotal}");
        Seen.Line(scope $"never more than 8 at once: {channel.Most >= 1 && channel.Most <= 8}");
        return Seen.Done(
            "600 jobs of 600, total 119400\n" +
            "never more than 8 at once: True\n");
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
