// expect: 0
// N29: a generic extension (`extension Box<T> where T : I { … }`) adds its
// fields and members to every monomorph whose arguments meet its `where`
// clauses (only those); `System.Collections.List<int>` names corlib's
// List; a dictionary initializer's tuple entries are Add's arguments.
using System;
using System.Collections;

class Program
{
	interface IGetExVal { int GetExVal(); }
	class Imp : IGetExVal { public int32 mVal = 999; public int GetExVal() => mVal; }

	class Box<T> { public int32 mA = 10; public int GetB() => 1; }

	extension Box<T> where T : IGetExVal
	{
		public T mTVal;
		public int mN = 7;
		public T GetIt() { return mTVal; }
		public int Ex() => mTVal.GetExVal() + mN;
	}

	extension Box<U>
	{
		public int Twice() => mA * 2;
	}

	public static int32 Main()
	{
		int32 bad = 0;
		Box<Imp> b = scope .();
		b.mTVal = scope Imp();
		if (b.GetIt().mVal != 999) { bad |= 1; }
		if (b.Ex() != 1006) { bad |= 2; }
		if (b.Twice() != 20) { bad |= 4; }
		Box<int> c = scope .();
		if (c.Twice() != 20 || c.GetB() != 1) { bad |= 8; }

		System.Collections.List<int> l = scope .();
		l.Add(3);
		if (l.Count != 1 || l[0] != 3) { bad |= 16; }

		Dictionary<String, int> d = scope .() { ("Abc", 123), ("Def", 234) };
		if (d.Count != 2 || d["Abc"] != 123 || d["Def"] != 234) { bad |= 32; }
		return bad;
	}
}
