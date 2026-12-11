// expect: 0
// N23: `e.Add(f)` / `e.Remove(f)` on an `Event<D>` are `e += f` / `e -= f`
// (upstream FuncRefs), and `=> obj` with `obj` an object of a class with an
// `Invoke()` method binds a delegate to `obj.Invoke`.
using System;
class Invoker {
	public int mA = 111;
	public void Invoke() { mA += 222; }
}
class Counter {
	public int mN;
	public void Bump() { mN += 1; }
}
class Holder {
	Event<Action> mEvt ~ _.Dispose();
	public int Run() {
		int bad = 0;
		Invoker invoker = scope .();
		mEvt.Add(new => invoker);
		mEvt();
		if (invoker.mA != 333) { bad |= 1; }
		Counter c = scope .();
		mEvt.Add(new => c.Bump);
		mEvt.Invoke();
		if (invoker.mA != 555 || c.mN != 1) { bad |= 2; }
		Action act = scope => invoker;
		act();
		if (invoker.mA != 777) { bad |= 4; }
		return bad;
	}
}
class Program {
	public static int32 Main() {
		int bad = 0;
		Holder h = scope .();
		bad |= h.Run();
		Event<Action> e = .();
		Counter c = scope .();
		Action f = new => c.Bump;
		e.Add(f);
		e.Add(new () => { c.mN += 10; });
		e();
		if (c.mN != 11) { bad |= 8; }
		e.Remove(f);
		e();
		if (c.mN != 21) { bad |= 16; }
		e.Dispose();
		return (int32)bad;
	}
}
