// expect: 0
// N29: generic typealiases: `typealias Name<T> = Target` at namespace level
// and in types, chained, and aliases of a generic type read through an
// instance (`Holder<float>.Items`).
using System;
using System.Collections;

typealias Ptr<T> = T;
typealias ConstPtr<T> = Ptr<T>;
typealias Pairs<K, V> = Dictionary<K, V>;

class Program {
	class Item { public int Member; }

	class Holder<T> {
		public typealias Num = int32;
		public typealias Items = List<T>;
		public typealias Map<T2> = Dictionary<T, T2>;
		public typealias Arr = T[];
		public typealias Fixed = T[3];
		public typealias Pair = (int, T);
		public typealias Getter = delegate T();

		public static int Count(Items items) { return items.Count; }
	}

	typealias Own<T> = List<T>;

	public static int32 Main() {
		int32 bad = 0;
		List<ConstPtr<Item>> items = scope .();
		items.Add(scope Item());
		items.Add(scope Item());
		for (var item in items) { item.Member = 3; }
		for (var item in items) { if (item.Member != 3) { bad |= 1; } }

		Holder<float>.Num n = 7;
		if (sizeof(Holder<float>.Num) != 4 || n != 7) { bad |= 2; }

		Holder<float>.Items fl = scope List<float>();
		fl.Add(1.5f);
		if (Holder<float>.Count(fl) != 1 || fl[0] != 1.5f) { bad |= 4; }

		Dictionary<float, int16> d = scope Holder<float>.Map<int16>();
		d[2.0f] = 5;
		Pairs<float, int16> d2 = d;
		if (d2[2.0f] != 5) { bad |= 8; }

		Holder<int32>.Fixed fx = .(1, 2, 3);
		if (fx[2] != 3 || sizeof(Holder<int32>.Fixed) != 12) { bad |= 16; }

		Holder<float>.Pair p = (4, 2.5f);
		if (p.0 != 4 || p.1 != 2.5f) { bad |= 32; }

		Own<int> o = scope .();
		o.Add(9);
		if (o[0] != 9) { bad |= 64; }

		Ptr<int64> big = 1L << 40;
		if (sizeof(Ptr<int64>) != 8 || big != 1L << 40) { bad |= 128; }
		var o3 = scope Own<uint16>();
		o3.Add(4);
		if (o3.Count != 1 || o3[0] != 4) { bad |= 256; }
		Holder<int32>.Getter g = scope () => 5;
		if (g() != 5) { bad |= 512; }
		return bad;
	}
}
