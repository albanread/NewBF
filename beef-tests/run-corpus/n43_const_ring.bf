// expect: 42
// N43: a type nested in a generic one with a constant, its enumerator for
// one; a constant of the method as the argument; another thread's variable.
using System;
using System.Collections;
using System.Threading;

class Ring<T, TSize> : IEnumerable<T> where TSize : const int
{
	T[TSize] mItems;
	int mHead, mCount;
	public int Count => mCount;
	public bool Full => mCount == TSize;

	public void Push(T item)
	{
		mItems[(mHead + mCount) % TSize] = item;
		if (Full) mHead = (mHead + 1) % TSize;
		else mCount++;
	}

	public ref T this[int i] => ref mItems[(mHead + i) % TSize];

	public Enumerator GetEnumerator() => .(this);

	public struct Enumerator : IEnumerator<T>
	{
		Ring<T, TSize> mRing;
		int mAt = 0;
		public this(Ring<T, TSize> r) { mRing = r; }
		public Result<T> GetNext() mut
		{
			if (mAt >= mRing.Count) return .Err;
			return mRing[mAt++];
		}
	}
}

class Program
{
	static int32 sDone;
	static int32 Done => Volatile.Read(ref sDone);

	static int Main()
	{
		const int cFive = 5;
		let r = scope Ring<int, 4>();
		for (int i < 7) r.Push(i * i);
		let s = scope Ring<String, cFive>();
		s.Push("a"); s.Push("bc");
		int bad = 0;
		String all = scope .();
		for (let v in r) all.AppendF("{} ", v);
		for (let v in s) all.Append(v);
		r[0] += 100;
		Ring<int, 4>.Enumerator e = r.GetEnumerator();
		if (e.GetNext() case .Ok(let v)) all.AppendF(" {}", v);
		if (all != "9 16 25 36 abc 109") { Console.WriteLine(all); bad++; }
		let t = scope Thread(new () => { Volatile.Write(ref sDone, 3); });
		t.Start(false);
		t.Join();
		if (Done != 3) bad++;
		return bad == 0 ? 42 : 1;
	}
}
