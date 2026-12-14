// expect: 67
// N46: which of several methods a generic one calls, where only the type
// arguments tell: a variable goes into no narrower number, a whole number goes
// into a `float` before an `Object`, and a tuple into `(K, V)` before a `T`.
using System;
using System.Collections;

class H
{
	public static int32 O(Object a) => 1;
	public static int32 O(int8 a) => 2;
	public static int32 P(Object a) => 1;
	public static int32 P(float a) => 2;
	public static int32 Q<T>(T v) where T : class, delete => 1;
	public static int32 Q<T>(T v) where T : struct => 2;
	public static int32 Q<K, V>((K key, V value) v) where K : var where V : var => 3;

	public static int32 CallO<T>(T v) where T : var => O(v);
	public static int32 CallP<T>(T v) where T : var => P(v);
	public static int32 CallQ<T>(T v) where T : struct => Q(v);
}

namespace System.Collections
{
	extension Dictionary<TKey, TValue>
	{
		public static bool operator==(Self a, Self b) => a.Count == b.Count;
	}
}

class Program
{
	public static int32 Main()
	{
		int32 n = 0;
		if (H.CallO((int8)4) == 2 && H.CallO((int64)4) == 1 && H.CallO((int16)4) == 1) n += 1;
		if (H.CallP((int32)5) == 2 && H.CallP(1.5f) == 2 && H.CallP("a") == 1) n += 2;
		if (H.CallQ(5) == 2 && H.CallQ(("A", "B")) == 3 && H.CallQ((1, 2.5f)) == 3) n += 64;
		// The operator of this program is seen here, but not by what compares
		// two arrays of a type of the corlib alone.
		Dictionary<int, int> a = scope .(), b = scope .();
		Dictionary<int, int>[2] x = .(a, a), y = .(b, b);
		if (!(a == b) || x == y || !(x != y) || x != x) n += 100;
		return n;
	}
}
