// expect: 0
// N44: generic types nested in generic ones, by their whole names, by their
// own inside the outer type and in what derives from it; what they are called;
// `T()` in generic code.
using System;
using System.Collections;

interface ISized { int Size(); }
struct Five : ISized { public int mN = 5; public int Size() => mN; }
class Base<X> { public X mX; }

class Outer<T> {
	public static int sN;
	public class Inner { public static int sN; public T mT; }
	public class Inner<U> : Base<U> {
		public static int sN;
		public U mU;
		public T mT;
		public Inner<U> Copy() { let c = new Inner<U>(); c.mU = mU; c.mT = mT; return c; }
		public class Deep<V> { public T a; public U b; public V c; }
	}
	public struct Pair<U> {
		public U mU;
		public T mT;
		public this(U u, T t) { mU = u; mT = t; }
		public static T Nothing() => default;
	}
	public enum Maybe<U> { case Some(U u, T t); case None; }
	public Pair<float> mPair;
	public Pair<U> Make<U>(U u, T t) => .(u, t);
	public static Maybe<int> Get(T t) => .Some(1, t);
}
class Other<T> { public class Inner<U> { public int F() => 9; } }
class Derived : Outer<int> { public Inner<int8> mI = new .() ~ delete _; }
class Held<T> where T : ISized, struct, new {
	public T mT = T();
	public class In<U> where U : class { public T mT = T(); public U mU; public int Go() => mT.Size(); }
	public int Go() { T a = T(); return a.Size() + mT.Size(); }
}

class Program {
	static T New<T>() where T : struct, new => T();

	static int Main() {
		let i = scope Outer<int>.Inner<float>();
		i.mU = 2.5f; i.mT = 7; i.mX = 1.5f;
		let c = i.Copy();
		defer delete c;
		if (c.mU != 2.5f || c.mT != 7 || i.mX != 1.5f) return 1;
		Outer<int>.Inner.sN = 1;
		Outer<int>.Inner<int>.sN = 2;
		Outer<int8>.Inner<int>.sN = 3;
		if (Outer<int>.Inner.sN != 1 || Outer<int>.Inner<int>.sN != 2 || Outer<int>.Inner<float>.sN != 0) return 2;
		let o = scope Outer<int>();
		let p = o.Make<int8>(3, 4);
		o.mPair.mU = 1.5f;
		o.mPair.mT = 5;
		if (p.mU != 3 || p.mT != 4 || o.mPair.mU + o.mPair.mT != 6.5f || sizeof(Outer<int32>.Pair<int8>) != 5) return 3;
		if (Outer<int>.Pair<String>.Nothing() != 0) return 4;
		let d = scope Outer<int8>.Inner<int16>.Deep<int32>();
		d.a = 1; d.b = 300; d.c = 70000;
		if ((int)d.a + d.b + d.c != 70301) return 5;
		let r = scope Derived();
		r.mI.mU = 1; r.mI.mT = 3;
		if (r.mI.mU + r.mI.mT != 4 || scope Other<int>.Inner<float>().F() != 9) return 6;
		switch (Outer<int>.Get(2)) { case .Some(let a, let b): if (a + b != 3) return 7; case .None: return 8; }
		List<Outer<int>.Inner<float>> l = scope .();
		l.Add(i);
		if (l[0].mU != 2.5f) return 9;
		let s = scope String();
		d.GetType().GetFullName(s); s.Append(' ');
		i.GetType().GetFullName(s); s.Append(' ');
		typeof(Outer<int>.Inner).GetFullName(s);
		if (s != "Outer<int8>.Inner<int16>.Deep<int32> Outer<int>.Inner<float> Outer<int>.Inner") { Console.WriteLine(s); return 10; }
		let h = scope Held<Five>.In<String>();
		h.mU = "x";
		if (h.Go() != 5 || scope Held<Five>().Go() != 10 || New<int>() != 0 || New<Five>().mN != 5) return 11;
		return 0;
	}
}
