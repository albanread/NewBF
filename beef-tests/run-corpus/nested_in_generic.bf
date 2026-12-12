// expect: 0
// N36: types nested in generic types use the outer type's parameters: two
// outers with an inner type of one name, a nested type of a nested type, use
// from a derived type, statics, and a nested type that names no parameter.
using System;
using System.Collections;

class Chain<T> {
	class Node {
		public T mVal;
		public Node mNext;
		public this(T val, Node next) { mVal = val; mNext = next; }
	}
	Node mHead;
	int mCount;

	public ~this() {
		Node n = mHead;
		while (n != null) { Node next = n.mNext; delete n; n = next; }
	}
	public void Push(T v) { mHead = new Node(v, mHead); mCount++; }
	public T Top => mHead.mVal;
	public Enumerator GetEnumerator() => Enumerator(mHead);

	public struct Enumerator : IEnumerator<T> {
		Node mAt;
		public this(Node at) { mAt = at; }
		public Result<T> GetNext() mut {
			if (mAt == null) return .Err;
			T v = mAt.mVal;
			mAt = mAt.mNext;
			return v;
		}
	}
}

class Bag<K> {
	public struct Enumerator {
		public K mKey;
		public int mN;
		public static Enumerator Of(K k) { Enumerator e; e.mKey = k; e.mN = 9; return e; }
		public struct Mark { public K mK; public int8 mB; }
		public Mark Make() { Mark m = .(); m.mK = mKey; m.mB = 3; return m; }
	}
	public struct Plain { public int32 mA; }
	public Plain mPlain;
	public Enumerator First(K k) => Enumerator.Of(k);
}

class IntBag : Bag<int32> {
	public int Seen() {
		Enumerator e = .Of(40);
		Enumerator.Mark m = e.Make();
		return e.mKey + m.mB;
	}
}

class Program {
	public static int32 Main() {
		int32 bad = 0;
		let c = scope Chain<int>();
		c.Push(1); c.Push(20); c.Push(300);
		if (c.Top != 300) { bad |= 1; }
		int s = 0;
		for (let v in c) { s += v; }
		if (s != 321) { bad |= 2; }
		let w = scope Chain<String>();
		w.Push("a"); w.Push("bc");
		Chain<String>.Enumerator we = w.GetEnumerator();
		if (we.GetNext().Value != "bc") { bad |= 4; }

		let b = scope Bag<int16>();
		Bag<int16>.Enumerator be = b.First(7);
		Bag<int16>.Enumerator.Mark mk = be.Make();
		if (be.mKey != 7 || be.mN != 9 || mk.mK != 7 || mk.mB != 3) { bad |= 8; }
		if (sizeof(Bag<int16>.Enumerator.Mark) != 3) { bad |= 16; }
		b.mPlain.mA = 5;
		Bag<int16>.Plain p = b.mPlain;
		if (p.mA != 5) { bad |= 32; }
		if ((scope IntBag()).Seen() != 43) { bad |= 64; }
		return bad;
	}
}
