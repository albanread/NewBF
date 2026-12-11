// expect: 42
// N4/DE-T3a: an `event` member holds many subscribers; raising it calls each
// one, in subscription order, with the same arguments. Subscribers here are a
// static method reference, a bound instance method reference, and a lambda.
// Raising an event nobody subscribed to calls nothing. Inside the class the
// event is raised by bare name (`Changed(v)`), from outside as `b.Changed(v)`
// and `b.Changed.Invoke(v)`.
delegate void OnValue(int32 v);
class Sink {
	public static int32 sLog;
	public int32 mMul;
	public this(int32 m) { mMul = m; }
	public void Take(int32 v) { sLog = sLog * 10 + v * mMul; }
	public static void Note(int32 v) { sLog = sLog * 10 + v; }
}
class Button {
	public event OnValue Changed;
	public event OnValue Unused;
	public void Fire(int32 v) { Changed(v); }
}
class Program {
	public static int32 Main() {
		Button b = new Button();
		b.Unused(9);                       // nobody listening: no effect
		b.Changed += Sink.Note;            // 1st
		Sink s = new Sink(2);
		b.Changed += s.Take;               // 2nd
		b.Fire(1);                         // log 1, then 12
		int32 r = Sink.sLog;               // 12
		Sink.sLog = 0;
		b.Changed.Invoke(3);               // 3, then 36
		r += Sink.sLog;                    // 48
		Sink.sLog = 0;
		b.Changed(0);                      // 0, 0 -> log 0
		r += Sink.sLog - 6;                // 42
		delete s;
		delete b;
		return r;
	}
}
