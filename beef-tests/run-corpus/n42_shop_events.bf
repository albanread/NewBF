// expect: 42
// N42: a day in a shop, its events taken from a heap by their time.
using System;
using System.Collections;

namespace Sim;

// A day in a small shop: events taken from a heap by their time.
class Heap<T> where T : delete
{
    List<T> mItems = new .() ~ DeleteContainerAndItems!(_);
    delegate int(T, T) mCompare ~ delete _;

    public this(delegate int(T, T) compare) { mCompare = compare; }
    public int Count => mItems.Count;
    public bool IsEmpty => mItems.IsEmpty;

    public void Push(T item)
    {
        mItems.Add(item);
        int at = mItems.Count - 1;
        while (at > 0)
        {
            let up = (at - 1) / 2;
            if (mCompare(mItems[at], mItems[up]) >= 0)
                break;
            Swap!(mItems[at], mItems[up]);
            at = up;
        }
    }

    public T Pop()
    {
        let top = mItems.Front;
        let last = mItems.PopBack();
        if (!mItems.IsEmpty)
        {
            mItems[0] = last;
            int at = 0;
            while (true)
            {
                var least = at;
                for (let child in (at * 2 + 1) ... Math.Min(at * 2 + 2, mItems.Count - 1))
                    if (mCompare(mItems[child], mItems[least]) < 0)
                        least = child;
                if (least == at)
                    break;
                Swap!(mItems[at], mItems[least]);
                at = least;
            }
        }
        return top;
    }
}

abstract class Event
{
    public DateTime mAt;
    public int32 mOrder;
    public this(DateTime at) { mAt = at; }
    public abstract void Happen(Shop shop);
}

class Arrive : Event
{
    int mItems;
    public this(DateTime at, int items) : base(at) { mItems = items; }
    public override void Happen(Shop shop)
    {
        shop.Log(this, scope $"a customer with {mItems} items");
        shop.mQueue.Add(mItems);
        shop.Serve(mAt);
    }
}

class Leave : Event
{
    public this(DateTime at) : base(at) { }
    public override void Happen(Shop shop)
    {
        shop.Log(this, "served");
        shop.mBusy = false;
        shop.Serve(mAt);
    }
}

class Shop
{
    public Queue<int> mQueue = new .() ~ delete _;
    public bool mBusy;
    public int mSold;
    TimeSpan mWorked;
    int32 mNextOrder;
    Heap<Event> mEvents = new .(new (a, b) =>
        {
            let c = a.mAt <=> b.mAt;
            return c != 0 ? c : a.mOrder <=> b.mOrder;
        }) ~ delete _;

    public void Plan(Event event)
    {
        event.mOrder = mNextOrder++;
        mEvents.Push(event);
    }

    public void Log(Event event, StringView what)
    {
        let name = event.GetType().GetName(.. scope .());
        Seen.Line(scope $"{event.mAt:HH:mm:ss} {name,-6} {what} ({mQueue.Count} wait)");
    }

    public void Serve(DateTime now)
    {
        if (mBusy || mQueue.IsEmpty)
            return;
        let items = mQueue.PopFront();
        mBusy = true;
        mSold += items;
        let time = TimeSpan.FromSeconds(30 + items * 15);
        mWorked += time;
        Plan(new Leave(now + time));
    }

    public void Run()
    {
        while (!mEvents.IsEmpty)
        {
            let event = mEvents.Pop();
            defer delete event;
            event.Happen(this);
        }
        Seen.Line(scope $"sold {mSold}, worked {mWorked}");
    }
}

class Program
{
    static int Main()
    {
        let shop = scope Shop();
        let open = DateTime(2026, 3, 2, 8, 59, 30);
        for (let (after, items) in (int, int)[?]((50, 2), (30, 5), (95, 1), (30, 3), (900, 1)))
            shop.Plan(new Arrive(open.AddSeconds(after), items));
        shop.Run();
        return Seen.Done(
            "09:00:00 Arrive a customer with 5 items (0 wait)\n" +
            "09:00:00 Arrive a customer with 3 items (0 wait)\n" +
            "09:00:20 Arrive a customer with 2 items (1 wait)\n" +
            "09:01:05 Arrive a customer with 1 items (2 wait)\n" +
            "09:01:45 Leave  served (3 wait)\n" +
            "09:03:00 Leave  served (2 wait)\n" +
            "09:04:00 Leave  served (1 wait)\n" +
            "09:04:45 Leave  served (0 wait)\n" +
            "09:14:30 Arrive a customer with 1 items (0 wait)\n" +
            "09:15:15 Leave  served (0 wait)\n" +
            "sold 12, worked 00:05:30\n");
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
