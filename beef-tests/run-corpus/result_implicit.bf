// expect: 42
// N25: a value converts to `Result<T>` (`return v;` in a
// method returning a Result), and a Result to its `T`, as upstream.
using System;

struct D {
	public int32 v;
	public this(int32 x) { v = x; }
}

class Program {
	static Result<D> Get() { return D(30); }
	static Result<int32> GetI() { return 5; }
	static Result<int32, bool> GetE(bool ok) {
		if (!ok) return .Err(false);
		return .Ok(4);
	}

	public static int32 Main() {
		int32 total = 0;
		if (Get() case .Ok(let x)) total += x.v;
		int32 i = GetI();
		total += i;
		total += GetE(true).Value;
		if (GetE(false) case .Err) total += 3;
		D d = Get();
		return total + (d.v == 30 ? 0 : 100);
	}
}
