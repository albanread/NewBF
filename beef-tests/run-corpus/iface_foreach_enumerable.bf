// expect: 67
// N3 task 3: `foreach` over a value typed as the corlib `IEnumerable<int32>`.
// `GetEnumerator()` dispatches through the itable and returns a HEAP
// `IEnumerator<int32>` that the loop owns: it is freed once on every exit edge
// (fall-off, `break`, and `return` from inside the body). The run corpus runs
// under the Stomp guard, so a double free here would abort. A value of the
// CONCRETE class `Upto` iterates through its own `IEnumerable<int32>` block.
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
class Upto : IEnumerable<int32> {
	int32 mN;
	public this(int32 n) { this.mN = n; }
	public IEnumerator<int32> GetEnumerator() { return new Counter(this.mN); }
}
class Program {
	static int32 Sum(IEnumerable<int32> xs) {
		int32 s = 0;
		for (var x in xs)
			s += x;
		return s;
	}
	static int32 FirstOver(IEnumerable<int32> xs, int32 k) {
		for (var x in xs) {
			if (x > k)
				return x;                  // the owned enumerator is freed here
		}
		return -1;
	}
	public static int32 Main() {
		Upto u = new Upto(6);
		int32 s = Sum(u);                  // 21
		int32 f = FirstOver(u, 3);         // 4
		int32 g = FirstOver(u, 99);        // -1
		int32 h = 0;
		for (var x in (IEnumerable<int32>)u) {
			if (x == 4)
				break;
			h += x;                        // 1 + 2 + 3 = 6
		}
		int32 c = 0;
		for (var x in u)
			c += x;                        // concrete receiver: 21
		// Each loop gets a fresh enumerator: summing twice gives the same value.
		int32 s2 = Sum(u);                 // 21
		delete u;
		return s + f + g + h + s2 + c - 5; // 21 + 4 - 1 + 6 + 21 + 21 - 5 = 67
	}
}
