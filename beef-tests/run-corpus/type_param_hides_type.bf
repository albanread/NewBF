// expect: 0
// N40: a type parameter wins over a type of its name in another namespace.
using System;
using System.Collections;
namespace A
{
	struct V { public int a; public this(int a) { this.a = a; } }
}
namespace B
{
	class Box { public int mN; public this() { mN = 7; } }
	class Cache<K, V> where K : IHashable where V : class, new, delete
	{
		Dictionary<K, V> mMap = new .() ~ { for (let v in _.Values) delete v; delete _; };
		public V Get(K key)
		{
			let n = new V();
			mMap.Add(key, n);
			return n;
		}
	}
	class Program
	{
		static int Main()
		{
			let c = scope Cache<String, Box>();
			return c.Get("a").mN - 7;
		}
	}
}
