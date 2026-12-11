// expect: 19
// N3 task 3: `foreach` over a value typed as the corlib `IEnumerator<int32>`.
// Every step dispatches `GetNext() -> Result<int32>` through the itable; `.Ok(v)`
// binds the loop variable, `.Err` ends the loop. The enumerator is NOT owned by
// the loop (the caller deletes it). `continue` and `break` are honoured.
class Counter : IEnumerator<int32> {
	int32 mI;
	int32 mN;
	public this(int32 n) { this.mI = 0; this.mN = n; }
	public Result<int32> GetNext() {
		if (this.mI >= this.mN)
			return .Err;
		this.mI = this.mI + 1;
		return .Ok(this.mI);
	}
}
class Program {
	static int32 SumOdd(IEnumerator<int32> e, int32 stop) {
		int32 s = 0;
		for (var x in e) {
			if (x % 2 == 0)
				continue;
			if (x > stop)
				break;
			s += x;
		}
		return s;
	}
	public static int32 Main() {
		Counter c = new Counter(10);
		int32 a = SumOdd(c, 7);            // 1 + 3 + 5 + 7 = 16 (stops at 9)
		// The same enumerator continues where `break` left it: 10, then .Err.
		IEnumerator<int32> e = c;
		int32 b = 0;
		for (var x in e)
			b += 1;                        // one element left (10)
		Counter d = new Counter(2);
		int32 t = 0;
		for (var x in (IEnumerator<int32>)d)
			t += x;                        // 1 + 2 = 3, minus 1 below
		delete c;
		delete d;
		return a + b + t - 1;              // 16 + 1 + 3 - 1 = 19
	}
}
