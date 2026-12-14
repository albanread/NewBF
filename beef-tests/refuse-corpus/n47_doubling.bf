// N47: a generic method that calls itself with types that double each time:
// forty steps of it were more than the compiler could ever write down.
using System;
using System.Collections;

class Program
{
	static int32 Twice<K, V>(K k, V v, int n)   // refuse: `Twice` has no end
	{
		if (n == 0)
			return 0;
		return 1 + Twice<(K, V), (K, V)>((k, v), (k, v), n - 1);   // refuse: cannot resolve
	}

	static int32 Main() => Twice<int, float>(1, 2, 3);
}
