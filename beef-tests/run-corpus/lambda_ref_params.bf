// expect: 0
// N36: a lambda whose `ref` parameter's type comes from a delegate type
// writes the caller's variable, wherever the lambda is given to one: a local,
// an argument, a field, a return, an event, a generic delegate.
using System;
delegate void Step(ref int x);
delegate void Change<T>(ref T x, T by);
class Holder { public Step mStep ~ delete _; public Event<Step> mEvent ~ _.Dispose(); }
class Program {
	static void Call(Step s, ref int x) { s(ref x); }
	static void Apply<T>(Change<T> c, ref T x, T by) { c(ref x, by); }
	static Step Make() { return new (x) => { x += 10; }; }

	public static int32 Main() {
		int32 bad = 0;
		int n = 1;
		Step s = scope (x) => { x += 1; };
		s(ref n);
		if (n != 2) { bad |= 1; }
		Call(scope (x) => { x *= 3; }, ref n);
		if (n != 6) { bad |= 2; }
		let h = scope Holder();
		h.mStep = new (x) => { x -= 2; };
		h.mStep(ref n);
		if (n != 4) { bad |= 4; }
		let m = Make();
		m(ref n);
		delete m;
		if (n != 14) { bad |= 8; }
		h.mEvent.Add(new (x) => { x += 5; });
		h.mEvent(ref n);
		if (n != 19) { bad |= 16; }
		Change<float> c = scope (x, by) => { x += by; };
		float f = 1;
		c(ref f, 2.5f);
		if (f != 3.5f) { bad |= 32; }
		Apply<int>(scope (x, by) => { x += by; }, ref n, 1);
		if (n != 20) { bad |= 64; }
		return bad;
	}
}
