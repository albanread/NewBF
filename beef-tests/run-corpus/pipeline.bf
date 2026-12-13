// expect: 42
// N41: lazy sequences: enumerator structs over enumerators, folding and grouping, with generic methods inferring from delegates.
using System;
using System.Collections;

struct Where<TEnum, T> : IEnumerator<T>, IEnumerable<T> where TEnum : IEnumerator<T>
{
	TEnum mFrom;
	delegate bool(T) mTest;
	public this(TEnum from, delegate bool(T) test) { mFrom = from; mTest = test; }
	public Result<T> GetNext() mut
	{
		while (mFrom.GetNext() case .Ok(let v))
			if (mTest(v)) return v;
		return .Err;
	}
	public Self GetEnumerator() => this;
}

struct Select<TEnum, T, R> : IEnumerator<R>, IEnumerable<R> where TEnum : IEnumerator<T>
{
	TEnum mFrom;
	delegate R(T) mTo;
	public this(TEnum from, delegate R(T) to) { mFrom = from; mTo = to; }
	public Result<R> GetNext() mut
	{
		if (mFrom.GetNext() case .Ok(let v)) return mTo(v);
		return .Err;
	}
	public Self GetEnumerator() => this;
}

struct Count : IEnumerator<int>, IEnumerable<int>
{
	int mAt, mStep;
	public this(int from, int step = 1) { mAt = from - step; mStep = step; }
	public Result<int> GetNext() mut { mAt += mStep; return mAt; }
	public Self GetEnumerator() => this;
}

static class Seq
{
	public static R Fold<T, R>(Span<T> s, R start, delegate R(R so, T v) f)
	{
		R so = start;
		for (let v in s) so = f(so, v);
		return so;
	}

	public static void GroupBy<T, K>(Span<T> s, delegate K(T) key, Dictionary<K, List<T>> into) where K : IHashable
	{
		for (let v in s)
		{
			if (into.TryAdd(key(v), ?, let list)) *list = new List<T>();
			(*list).Add(v);
		}
	}

	public static (int at, T best)? MaxBy<T>(List<T> s, delegate int(T) by)
	{
		(int at, T best)? r = null;
		for (let v in s)
			if (r == null || by(v) > by(r.Value.best)) r = (@v.Index, v);
		return r;
	}
}

class Program
{
	public static int32 Main()
	{
		int bad = 0;
		delegate bool(int) odd = scope (v) => v % 2 != 0;
		delegate String(int) name = scope (v) => v % 3 == 0 ? "fizz" : "no";
		int fizz = 0, seen = 0;
		for (let s in Select<Where<Count, int>, int, String>(.(.(1, 2), scope (v) => v % 5 != 0), name))
		{
			if (s == "fizz") fizz++;
			if (++seen == 10) break;
		}
		if (fizz != 3) { Console.WriteLine(fizz); bad++; }
		int sum = 0;
		List<int> list = scope .() { 5, 2, 9, 4, 7 };
		for (let v in Where<List<int>.Enumerator, int>(list.GetEnumerator(), odd)) sum += v;
		if (sum != 21) bad++;
		String joined = scope .();
		let length = Seq.Fold<int, int>(list, 0, scope (so, v) => { joined.AppendF("{},", v); return so + v; });
		if (length != 27 || joined != "5,2,9,4,7,") bad++;
		Dictionary<bool, List<int>> groups = scope .();
		Seq.GroupBy<int, bool>(list, odd, groups);
		if (groups[true].Count != 3 || groups[false][1] != 4) bad++;
		for (let l in groups.Values) delete l;
		let most = Seq.MaxBy(list, scope (v) => (v * 7) % 10);
		if (most.Value.at != 3 && most?.best != 7) bad++;
		if (Seq.MaxBy(scope List<int>(), scope (v) => v) != null) bad++;
		return bad == 0 ? 42 : (.)bad;
	}
}
