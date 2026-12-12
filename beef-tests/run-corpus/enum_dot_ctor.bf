// expect: 0
// N37: a `.Case` as a constructor's argument, of a class, a struct, a generic
// and a `List<E>.Add`: `new Foo(.B)` ran no constructor and left the fields
// zero. `~ delete _` of a `T[]` field of a generic class.
using System;
using System.Collections;

enum E { A, B }
enum G { B, A }
class Foo {
	public E mK;
	public int mN;
	public this(E k) { mK = k; mN = 1; }
	public this(G k, int n) { mN = (int)k + n; }
}
struct Sv { public E mK; public this(E k) { mK = k; } }
class Pair<K> {
	public K mK;
	public this(K k) { mK = k; }
	public void Say(String s) { s.AppendF($"{mK} "); }
}
class Holder<T> {
	public Pair<T> mP ~ delete _;
	public T[] mA ~ delete _;
	public int[] mI;
	public this(T t) { mP = new .(t); mA = new T[2](t, t); mI = new int[2](1, 2); }
	public ~this() { delete mI; }
	public void Say(String s) { s.AppendF($"{mP.mK} {mA[0]} {this.mP.mK} "); mP.Say(s); }
}

class Program {
	public static int32 Main() {
		let p = scope Foo(.B);
		if (p.mK != .B || p.mN != 1) { return 1; }
		let q = scope Foo(.A, 2);
		if (q.mN != 3) { return 2; }
		Sv v = .(.B);
		if (v.mK != .B) { return 3; }
		v = Sv(.B);
		if (v.mK != .B) { return 4; }
		String s = scope .();
		let g = scope Pair<E>(.B);
		g.Say(s);
		List<E> l = scope .();
		l.Add(.B);
		l.Add(E.A);
		if (l[0] != .B || l.Count != 2) { return 5; }
		{
			let h = scope Holder<E>(.B);
			h.Say(s);
			s.AppendF($"{h.mP.mK} {h.mA[1]}");
		}
		if (s != "B B B B B B B") { Console.WriteLine(s); return 6; }
		return 0;
	}
}
