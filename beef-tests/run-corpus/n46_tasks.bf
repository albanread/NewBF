// expect: 42
// N46: Task, Task<T>, ThreadPool: tasks that wait for tasks, detached ones,
// continuations, a cancellation.
using System;
using System.Collections;
using System.Threading;
using System.Threading.Tasks;

// What the program says, to be looked at when it is done.
static class Out {
	static String sText = new .() ~ delete _;
	public static void Put<T>(T v) { sText.AppendF("{}", v); }
	public static void Line<T>(T v) { sText.AppendF("{}\n", v); }
	public static void End() { sText.Append('\n'); }
	public static void PutF(StringView f, params Object[] args) { sText.AppendF(f, params args); }
	public static void LineF(StringView f, params Object[] args) { sText.AppendF(f, params args); sText.Append('\n'); }
	public static bool Is(StringView want) {
		if (sText == want) { return true; }
		Console.WriteLine("got:\n{}", sText);
		return false;
	}
}

class Program {
	static int sSum;
	static int Fib(int n) { return n < 2 ? n : Fib(n - 1) + Fib(n - 2); }
	static void Add() { Interlocked.Add(ref sSum, 1000); }
	static int32 Main() {
		for (int i < 40) {
			let t = scope Task(new [=i] () => { Interlocked.Add(ref sSum, i); });
			t.Start();
			t.Wait();
			Runtime.Assert(t.IsCompleted);
		}
		Out.Line(sSum);
		// Many at once, and their values.
		let all = scope List<Task<int>>();
		for (int i < 20) {
			let t = new Task<int>(new [=i] (o) => Fib(i), null, default, .None);
			all.Add(t);
			t.Start();
		}
		int total = 0;
		for (let t in all) { total += t.Result; delete t; }
		Out.Line(total);
		// Tasks that wait for tasks, more than there are threads.
		let outer = scope List<Task<int>>();
		for (int i < 12) {
			let t = new Task<int>(new [=i] (o) => {
				let inner = scope Task<int>(new [=i] (p) => i * 10, null, default, .None);
				inner.Start();
				return inner.Result + (int)o;
			}, new box i, default, .None);
			outer.Add(t);
			t.Start();
		}
		total = 0;
		for (let t in outer) { total += t.Result; delete t.AsyncState; delete t; }
		Out.Line(total);
		// Detached ones; what is queued is waited for by an event.
		let done = scope WaitEvent();
		int left = 50;
		for (int i < 50) {
			let t = new Task(new [&] () => { if (Interlocked.Decrement(ref left) == 0) done.Set(); });
			if (i % 2 == 0) t.Detach();
			t.Start();
			if (i % 2 == 1) t.Detach();
		}
		done.WaitFor();
		Out.Line(left);
		// A continuation, before and after it is done.
		String text = scope .();
		let s = new Task<String>(new (o) => { Thread.Sleep(2); return new String("made"); }, null, default, .None);
		delegate void(Task<String>) use = scope [&] (t) => { text.AppendF("<{}>", t.Result); };
		s.ContinueWith(use);
		s.Start();
		let made = s.Result;
		s.ContinueWith(use);
		delete made;
		delete s;
		Out.Line(text);
		// The pool by itself.
		int n = 0;
		let ready = scope WaitEvent();
		for (int i < 30) ThreadPool.QueueUserWorkItem(new [&] () => { if (Interlocked.Increment(ref n) == 30) ready.Set(); });
		ready.WaitFor();
		Out.Line(n);
		sSum = 0;
		for (int i < 10) ThreadPool.QueueUserWorkItem(new => Add);
		while (Interlocked.Load(ref sSum) != 10000) Thread.Sleep(0);
		Out.Line(sSum);
		let src = scope CancellationTokenSource();
		let c = scope Task(new () => { sSum = -1; }, src.Token);
		src.Cancel();
		c.Start();
		c.Wait();
		Out.LineF("{} {}", c.IsCanceled, sSum);
		Out.Line(c.Wait(10));
		let never = scope Task(new () => { });
		Out.Line(never.IsCompleted);
		return Out.Is(
		"780\n" +
		"10945\n" +
		"726\n" +
		"0\n" +
		"<made><made>\n" +
		"30\n" +
		"10000\n" +
		"True 10000\n" +
		"True\n" +
		"False\n") ? 42 : 1;
	}
}
