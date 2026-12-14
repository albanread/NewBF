// N45: an overload that is closer for what `T` is in one instance, and that
// NewBF cannot call there.
using System;
using System.Collections;

class Program
{
	static int Two<A, B>(A a, B b) => 1;
	static int Two<A>(A a, int b) => 2;
	static int TwoOf<A, B>(A a, B b) => Two(a, b); // refuse: there is a closer one

	static int Kind<T>(T v) => 1;
	static int Kind<K, V>((K key, V value) v) => 2;
	static int KindOf<T>(T v) => Kind(v); // refuse: there is a closer one

	static int Main()
	{
		int n = TwoOf("a", 1);
		n += KindOf((1, "a"));
		return n;
	}
}
