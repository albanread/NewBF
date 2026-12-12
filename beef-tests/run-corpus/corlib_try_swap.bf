// expect: 0
// N38: the corlib's `Try!`, `TrySilent!` and `Swap!`.
using System;

class Program
{
	enum Fault { Small, Large }

	static Result<int, Fault> Check(int v)
	{
		if (v < 10) return .Err(.Small);
		if (v > 99) return .Err(.Large);
		return v;
	}

	static Result<int, Fault> Sum(int a, int b)
	{
		int x = Try!(Check(a));
		let y = Try!(Check(b));
		return x + y;
	}

	static int Quiet(int a)
	{
		return TrySilent!(Check(a)) + 1;
	}

	static Result<void> Plain(int a)
	{
		Try!(Check(a));
		return .Ok;
	}

	static Result<int> Half(int a)
	{
		if (a % 2 != 0) return .Err;
		return a / 2;
	}

	static Result<int> Quarter(int a)
	{
		return Try!(Half(Try!(Half(a))));
	}

	static int32 Main()
	{
		if (Sum(20, 30).Value != 50) return 1;
		if (!(Sum(5, 30) case .Err(.Small))) return 2;
		if (!(Sum(20, 300) case .Err(.Large))) return 3;
		if (Quiet(20) != 21 || Quiet(5) != 0) return 4;
		if (Plain(20) case .Err) return 5;
		if (Plain(5) case .Ok) return 6;
		if (Quarter(12).Value != 3 || !(Quarter(6) case .Err)) return 8;
		int a = 1, b = 2;
		Swap!(a, b);
		if (a != 2 || b != 1) return 7;
		return 0;
	}
}
