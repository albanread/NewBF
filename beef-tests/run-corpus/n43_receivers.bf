// expect: 42
// N43: a generic method is called on whatever gives its object: a static, a
// property, what a base class has, an element, a cast. And `StreamWriter.Flush`,
// `ToString` with a culture, and a delegate taken off an event with `true`.
using System;
using System.Collections;
using System.IO;

class Entity
{
	public Entity mNext;
	public int mN;
	public Entity Same => this;
	public Entity Me() => this;
	public T Default<T>() => default;
	public T Give<T>(T x) => x;
}

struct Small
{
	public int mN;
	public T Give<T>(T x) => x;
	public T Count<T>(T x) mut { mN++; return x; }
}

struct Holder { public Entity mE; public Small mS; }

class Base
{
	public Entity mE = new .() ~ delete _;
	public Entity Prop => mE;
	public List<Entity> mList = new .() ~ delete _;
	public Holder mHold;
	public Event<delegate void()> mEvent ~ _.Dispose();
}

class Derived : Base
{
	static Entity sE = new .() ~ delete _;
	static Small sS;

	public int Run()
	{
		mE.mNext = mE;
		mList.Add(mE);
		mHold.mE = mE;
		Result<Entity> r = mE;
		int n = sE.Default<int>() + sE.Give(1) + mE.Give(1) + this.mE.Give(1) + base.mE.Give(1) + Prop.Give(1) + this.Prop.Give(1);
		n += Prop.mNext.Give(1) + mE.Same.Give(1) + mE.Me().Give(1) + mList[0].Give(1) + mList.Front.Give(1) + mHold.mE.Give(1);
		n += r.Value.Give(1) + Derived.sE.Give(1) + ((Entity)mE).Give(1) + mList[0].mNext.Same.Me().Give(1);
		n += Prop.Give<int>(1) + this.mE.Default<int>() + r.Value.Default<int>() + mHold.mS.Give(1);
		sS.Count(1); mHold.mS.Count("a"); this.mHold.mS.Count<int>(2); Derived.sS.Count(3);
		Console.WriteLine("{} {} {}", n, sS.mN, mHold.mS.mN);
		return n + sS.mN + mHold.mS.mN;
	}
}

class Program
{
	static int sCalls;

	static int Main()
	{
		let d = scope Derived();
		if (d.Run() != 22) return 1;

		delegate void() f = new () => { sCalls++; };
		d.mEvent.Add(f);
		d.mEvent();
		d.mEvent.Remove(f, true);
		if (d.mEvent.HasListeners || sCalls != 1) return 2;

		let mem = scope MemoryStream();
		let w = scope StreamWriter(mem, .UTF8, 64);
		w.AutoFlush = true;
		w.WriteLine("a {}", 1).IgnoreError();
		w.Flush();
		if (mem.Length != 4) return 3;

		String s = scope .();
		255.ToString(s, "X", null);
		(1.5).ToString(s, "", null);
		Console.WriteLine(s);
		return s == "FF1.5" ? 42 : 4;
	}
}
