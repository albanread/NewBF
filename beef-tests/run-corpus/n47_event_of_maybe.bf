// expect: 7
// N47: `a?.mEvent.Remove(scope => M, true);`
using System;
class W { public Event<delegate void(int)> mOn ~ _.Dispose(); public int n; }
class Program
{
	W mW; int got;
	public this(W w) { mW = w; mW.mOn.Add(new => OnDel); }
	public ~this() { mW?.mOn.Remove(scope => OnDel, true); }
	void OnDel(int a) { got += a; mW.n = got; }
	public static int32 Main()
	{
		W w = scope W();
		{ Program p = scope Program(w); w.mOn(3); w.mOn(4); }
		w.mOn(50);
		return (int32)w.n;
	}
}
