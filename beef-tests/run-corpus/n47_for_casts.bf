// expect: 28
// N47: `for (Derived d in bases) d.M();` without braces, and a tuple in a tuple there.
using System; using System.Collections;
class I { public int n; public void Set(int a) { n = a; } }
class J : I { public void Put(int a) { n += a * 2; } }
class Program {
	static List<I> l = new .() ~ DeleteContainerAndItems!(_);
	public static int32 Main() {
		l.Add(new J()); l.Add(new J());
		for (J c in l)
			c.Put(5);
		for (J c in l) c.Set(c.n + 1);
		List<(int, (int, int))> t = scope .(); t.Add((1, (2, 3)));
		int r = 0;
		for (let (a, (b, c)) in t) r += a + b + c;
		for (let c in l) r += c.n; return (int32)r; // 28
	}
}
