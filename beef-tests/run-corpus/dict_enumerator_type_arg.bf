// expect: 0
// N36: `Dictionary<K, V>.Enumerator` is an `IEnumerator<(K key, V value)>`,
// and a type nested in a generic type is a type argument.
using System;
using System.Collections;

class Outer<T> {
	public struct Cursor : IEnumerator<T> {
		public T mVal;
		public int mLeft;
		public Result<T> GetNext() mut {
			if (mLeft-- <= 0) return .Err;
			return .Ok(mVal);
		}
	}

	public class Node {
		public T mItem;
		public int Twice(int a) { return a * 2; }
	}

	public T mSeed;

	public Cursor Walk(int n) {
		Cursor c = .();
		c.mVal = mSeed;
		c.mLeft = n;
		return c;
	}
}

class Program {
	static int Count1<T>(IEnumerator<T> e) {
		int n = 0;
		for (let v in e) { n++; }
		return n;
	}

	static int Count2<TEnumerator, TElement>(TEnumerator e) where TEnumerator : IEnumerator<TElement> {
		int n = 0;
		for (let v in e) { n++; }
		return n;
	}

	static int Pairs<K, V>(Dictionary<K, V> d) where K : IHashable {
		int n = Count1(d.GetEnumerator());
		n += 10 * Count1((IEnumerator<(K key, V value)>)d.GetEnumerator());
		return n + 100 * Count2<Dictionary<K, V>.Enumerator, (K key, V value)>(d.GetEnumerator());
	}

	static int SumKeys(Dictionary<int, float>.Enumerator e0) {
		var e = e0;
		int s = 0;
		for (let kv in e) { s += kv.key * (int)kv.value; }
		return s;
	}

	static int SizeOf<T>() { return sizeof(T); }

	public static int32 Main() {
		int32 bad = 0;
		let d = scope Dictionary<int, float>();
		d[1] = 10;
		d[2] = 20;
		d[3] = 30;
		if (Pairs(d) != 333) { bad |= 1; }
		if (SumKeys(d.GetEnumerator()) != 140) { bad |= 2; }

		// The pair is the tuple, by name and by position.
		for (let kv in d) {
			(int key, float value) t = kv;
			if (t.value != t.key * 10 || kv.0 != kv.key) { bad |= 4; }
		}
		for (let (k, v) in d) { if (v != k * 10) { bad |= 8; } }

		// A type nested in a generic type, as a type argument.
		let o = scope Outer<int16>();
		o.mSeed = 7;
		if (Count2<Outer<int16>.Cursor, int16>(o.Walk(5)) != 5) { bad |= 16; }
		// (N42: the `int` lies first.)
		if (SizeOf<Outer<int16>.Cursor>() != 10) { bad |= 32; }
		if (SizeOf<Outer<int16>.Cursor>() != sizeof(Outer<int16>.Cursor)) { bad |= 64; }
		let l = scope List<Outer<int16>.Cursor>();
		l.Add(o.Walk(2));
		l.Add(o.Walk(3));
		if (l[1].mLeft != 3 || l[0].mVal != 7) { bad |= 128; }
		let nodes = scope List<Outer<String>.Node>();
		nodes.Add(scope .() { mItem = "abc" });
		if (nodes[0].mItem != "abc" || nodes[0].Twice(4) != 8) { bad |= 256; }
		return bad;
	}
}
