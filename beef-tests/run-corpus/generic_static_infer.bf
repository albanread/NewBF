// expect: 0
// N35: `Bin<Thing>.Make(3, 4)` and `Bin<Thing> p = .Make(3, 4)` infer the
// method's type arguments; a method whose `where` the type's argument does
// not meet is not there; `Append(StringView)`. N42: `.("wxyz", 2)` is the
// text from its third letter on, as upstream: a text is a `String` first.
using System;
class Thing { public int mA; public this(int a, int b) { mA = a + b; } }
class Plain { public int mZ = 6; }
class Bin { public int mOther; }
class Bin<T> {
	public T mVal;
	public static Bin<T> Make() where T : new { let r = new Bin<T>(); r.mVal = new T(); return r; }
	public static Bin<T> Make<A>(A a) { let r = new Bin<T>(); r.mVal = new T(a); return r; }
	public static Bin<T> Make<A, B>(A a, B b) { let r = new Bin<T>(); r.mVal = new T(a, b); return r; }
	public static T Get(Self p) => p.mVal;
}
class Program {
	public static int32 Main() {
		Bin<Thing> p = Bin<Thing>.Make(3, 4);
		if (p.mVal.mA != 7) return 1;
		Bin<Thing> q = .Make(3, 5);
		if (Bin<Thing>.Get(q).mA != 8) return 2;
		Bin<String> s = .Make("abc");
		if (s.mVal.Length != 3) return 3;
		StringView v = .("wxyz", 2);
		s.mVal.Append(v);
		if (s.mVal != "abcyz") return 4;
		Bin<Plain> e = .Make();
		if (e.mVal.mZ != 6) return 5;
		delete p.mVal; delete q.mVal; delete s.mVal; delete e.mVal;
		delete p; delete q; delete s; delete e;
		return 0;
	}
}
