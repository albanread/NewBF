// expect: 42
// N46: Event<D>: what it has besides + and -, and what happens when a handler
// takes itself out or adds another (the next one was left out, for this round).
using System;
using System.Collections;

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

delegate void Named(int a, int b);
class Button {
	public Event<delegate void(int)> mOnClick ~ _.Dispose();
	public Event<Named> mOnDrag = .() ~ _.Dispose();
	public Event<Action> mOnClosed ~ _.Dispose();
	public Event<delegate int(int)> mAsk ~ _.Dispose();
	public void Click(int n) { mOnClick(n); }
}
class Program {
	static int sSum;
	static void Static(int n) { sSum += n * 100; }
	int mN;
	void Own(int n) { mN += n; }
	static int32 Main() {
		let b = scope Button();
		Out.LineF("{} {} {}", b.mOnClick.HasListeners, b.mOnClick.Count, b.mOnClick.IsEmpty);
		b.Click(1);
		b.mOnClick.Add(new (n) => { sSum += n; });
		b.Click(2);
		Out.Line(sSum);
		b.mOnClick.Add(new => Static);
		let p = scope Program();
		b.mOnClick.Add(new => p.Own);
		b.mOnClick.Invoke(3);
		Out.LineF("{} {} {}", sSum, p.mN, b.mOnClick.Count);
		delegate void(int) same = scope => p.Own;
		Out.Line(b.mOnClick.Contains(same));
		Out.Line(b.mOnClick.Remove(same, true) case .Ok);
		Out.Line(b.mOnClick.Remove(same, true) case .Ok);
		b.Click(1);
		Out.LineF("{} {} {}", sSum, p.mN, b.mOnClick.Count);
		b.mOnDrag.Add(new (a, b) => { sSum = a * b; });
		b.mOnDrag(6, 7);
		Out.Line(sSum);
		b.mOnDrag.AddFront(new (a, b) => { sSum = 1; });
		b.mOnDrag(6, 8);
		Out.Line(sSum);
		// One that takes itself out, and one that adds another.
		int rounds = 0;
		delegate void() once = null;
		once = new [&] () => { rounds++; b.mOnClosed.Remove(once).IgnoreError(); };
		b.mOnClosed.Add(once);
		bool added = false;
		b.mOnClosed.Add(new [&] () => { rounds += 10; if (!added) { added = true; b.mOnClosed.Add(new [&] () => { rounds += 100; }); } });
		b.mOnClosed();
		Out.LineF("{} {}", rounds, b.mOnClosed.Count);
		b.mOnClosed();
		Out.Line(rounds);
		delete once;
		Out.Line(b.mAsk(5));
		b.mAsk.Add(new (n) => n + 1);
		b.mAsk.Add(new (n) => n * 2);
		Out.Line(b.mAsk(5));
		int all = 0;
		return Out.Is(
		"False 0 True\n" +
		"2\n" +
		"305 3 3\n" +
		"True\n" +
		"True\n" +
		"False\n" +
		"406 3 2\n" +
		"42\n" +
		"48\n" +
		"111 2\n" +
		"221\n" +
		"0\n" +
		"10\n") ? 42 : 1;
	}
}
