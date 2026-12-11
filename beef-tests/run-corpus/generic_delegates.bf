// expect: 52
// N6: generic delegates. The corlib's Action<T>, Func<…, TResult> and
// Predicate<T> (upstream's `delegate bool Predicate<T>(T val)`): a lambda
// local takes its param types from the instantiation, a static method ref
// converts to one, a generic method takes a `Func<T, R>` parameter
// (instantiated under its env), a lambda argument is target-typed by
// `Func<int32, int32, int32>`, and an event of type `Action<int32>` takes a
// bound method ref and a lambda subscriber.
class Counter {
	public int32 mTotal;
	public void Add(int32 v) { mTotal += v; }
	public event Action<int32> OnValue;
}
class Program {
	static int32 sSeen = 0;
	static void Note(int32 v) { sSeen += v; }
	static int32 Twice(int32 x) { return x * 2; }
	static R Apply<T, R>(Func<T, R> f, T x) { return f(x); }
	static int32 Sum(Func<int32, int32, int32> f) { return f(3, 4); }
	public static int32 Main() {
		Func<int32, int32> inc = (x) => x + 1;
		Func<int32, int32> dbl = Program.Twice;
		Predicate<int32> even = (x) => x % 2 == 0;
		Func<int32> seven = () => 7;
		Action<int32> note = Program.Note;
		note(5);
		int32 r = inc(1) + dbl(3) + seven() + sSeen;   // 2 + 6 + 7 + 5 = 20
		if (!even(4) || even(3)) { return -1; }
		r += Sum((a, b) => a * b);                         // 12 → 32
		r += Apply<int32, int32>(inc, 9);                  // 10 → 42
		Counter c = new Counter();
		c.OnValue += c.Add;
		c.OnValue += (v) => { Program.sSeen += v; };
		c.OnValue(10);
		r += c.mTotal + (sSeen - 15);                      // 10 + 0 → 52
		delete c;
		return r;
	}
}
