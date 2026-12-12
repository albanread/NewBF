// expect: 0
// N36: types named like the corlib's inside namespaces and other types,
// generic ones too: each place means the nearest, as in any scope.
using System;
using System.Collections;

namespace Shop
{
	class Pool { public int mLanes = 6; }
	struct List<T> { public T mOnly; public int Tag => 1; }
	class Till
	{
		public List<int> mOwn;
		public Pool mPool = new Pool() ~ delete _;
		public int Sum() { mOwn.mOnly = 5; return mOwn.mOnly + mOwn.Tag + mPool.mLanes; }
	}
	namespace Back
	{
		class Store { public List<int> mToo; public int Tag() { return mToo.Tag; } }
	}
}

namespace Other
{
	using Shop;
	class User { public int Tag() { List<char8> l = .() { mOnly = 'a' }; return l.Tag; } }
}

class Outer
{
	public class Queue { public int mN = 1; }
	public struct Option<T> { public T mV; public int Two => 2; }
	public Option<int> mO;
	public int Go() { mO.mV = 3; return mO.mV + mO.Two; }
}
class Inner : Outer { public int Again() { Option<int8> o = .() { mV = 4 }; return o.mV + o.Two; } }

class Program
{
	public static int32 Main()
	{
		int32 bad = 0;
		Shop.Till till = scope Shop.Till();
		if (till.Sum() != 12 || scope Shop.Back.Store().Tag() != 1 || scope Other.User().Tag() != 1) { bad |= 1; }
		// Here `List` is the corlib's.
		List<int> l = scope List<int>();
		l.Add(1); l.Add(2);
		Shop.List<int> s = .() { mOnly = 9 };
		if (l.Count != 2 || s.mOnly != 9 || s.Tag != 1) { bad |= 2; }
		Outer o = scope Outer();
		Inner i = scope Inner();
		Outer.Option<int> oo = .() { mV = 7 };
		Option<int> co = .Some(4);
		int got = 0;
		if (co case .Some(let v)) { got = v; }
		if (o.Go() != 5 || i.Again() != 6 || oo.mV + oo.Two != 9 || got != 4) { bad |= 4; }
		Shop.Pool p = scope Shop.Pool();
		Outer.Queue q = scope Outer.Queue();
		if (p.mLanes != 6 || q.mN != 1) { bad |= 8; }
		return bad;
	}
}
