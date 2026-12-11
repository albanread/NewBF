// expect: 42
// N4/DE-T3b: `e -= f` removes the first subscriber whose code AND target both
// equal f's; the others still fire. A bound reference to the same method on a
// DIFFERENT receiver is a different subscriber. Removing an absent subscriber
// changes nothing. Subscribing past the initial buffer grows it (5 > 4).
delegate void Tick();
class Counter {
	public int32 mHits;
	public void Hit() { mHits++; }
}
class Clock {
	public event Tick OnTick;
	public void Step() { OnTick(); }
}
class Program {
	public static int32 Main() {
		Clock c = new Clock();
		Counter a = new Counter();
		Counter b = new Counter();
		c.OnTick += a.Hit;
		c.OnTick += b.Hit;
		c.OnTick += a.Hit;
		c.OnTick += b.Hit;
		c.OnTick += a.Hit;                 // 5 subscribers: a b a b a
		c.Step();                          // a 3, b 2
		c.OnTick -= b.Hit;                 // removes the first b: a a b a
		c.Step();                          // a 6, b 3
		c.OnTick -= a.Hit;
		c.OnTick -= a.Hit;
		c.OnTick -= a.Hit;                 // only b left
		c.OnTick -= a.Hit;                 // absent: no change
		c.Step();                          // b 4
		int32 r = a.mHits * 10 + b.mHits;  // 64
		c.OnTick -= b.Hit;
		c.Step();                          // nobody
		r -= 22;                           // 42
		delete a;
		delete b;
		delete c;
		return r;
	}
}
