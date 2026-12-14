// expect: 42
// N46: a Task<T> deleted while a thread is at it waits for that thread before
// its function and its continuations go; and a handler that is added while the
// event is called is called in the same round.
using System;
using System.Threading;
using System.Threading.Tasks;

class Bell { public Event<delegate void()> mRung ~ _.Dispose(); }

class Program {
	static int sRan;
	static int sRings;
	static Bell sBell;

	static int32 Slow(Object o) { Thread.Sleep(30); sRan++; return 7; }
	static void Late() { sRings += 100; }
	static void First() {
		sRings++;
		if (sRings == 1) sBell.mRung.Add(new => Late);
	}

	static int32 Main() {
		for (int i < 5) {
			let t = new Task<int32>(new => Slow, null, default, .None);
			delegate void(Task<int32>) then = scope (x) => { sRan += 10 * x.Result; };
			t.ContinueWith(then);
			t.Start();
			// (Deleted at work, or while it still waits for a thread.)
			if (i % 2 == 0) Thread.Sleep(10);
			delete t;
		}
		sBell = scope Bell();
		sBell.mRung.Add(new => First);
		sBell.mRung();
		Console.WriteLine("{} {}", sRan, sRings);
		return sRan == 355 && sRings == 101 ? 42 : 1;
	}
}
