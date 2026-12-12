// expect: 0
// N32: a `for` over an enumerator object (only `GetNext`) calls its
// `Dispose()` once on every exit: falling off, `break` and `return`. The
// count loop `for (int i < n)` reads `n` again before each pass.
using System;
using System.Collections;
class Counter : IEnumerator<int32>
{
	public int mDispCount;
	public int32 mLeft;
	public void Dispose() { mDispCount++; }
	public Result<int32> GetNext()
	{
		if (mLeft <= 0)
			return .Err;
		mLeft--;
		return .Ok(mLeft);
	}
}
class Program {
	static int sCalls = 0;
	static int Bound() { return 10 + sCalls++ / 2; }
	static int FirstOf(Counter c)
	{
		for (var v in c)
			return v;
		return -1;
	}
	public static int32 Main() {
		int32 bad = 0;
		Counter c = scope .();
		c.mLeft = 3;
		int sum = 0;
		for (var v in c) sum += v;
		if (sum != 3 || c.mDispCount != 1) bad |= 1;
		c.mLeft = 3;
		for (var v in c) break;
		if (c.mDispCount != 2) bad |= 2;
		if (FirstOf(c) != 1 || c.mDispCount != 3) bad |= 4;
		int iterations = 0;
		for (int i < Bound()) iterations++;
		if (iterations != 19 || sCalls != 20) bad |= 8;
		int n = 0;
		for (let j < 4) n += j;
		if (n != 6) bad |= 16;
		return bad;
	}
}
