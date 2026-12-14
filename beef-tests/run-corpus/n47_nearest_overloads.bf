// expect: 127
// N47: an overload of a base beside an override, overloaded local functions that call each other, and a static of the type around.
using System;
using System.Collections;
enum Kind1 { Ignore, Other, Tooltip }
enum Kind2 { Ignore, ContinueFailure, Modal = 8, Tooltip = 16 }
class WBase { public enum Flags { A = 1, Tooltip = 2, Modal = 4 } }
class Other { public enum Flags { Z = 1, Modal = 2 } public Flags mWF; }
class Win : WBase { public Flags mWF; public Win mParent; }
public static class Stats
{
	public enum Category : int32 { Excluded, Main }
	public struct Scope1 : IDisposable
	{
		int32 mPrev;
		public this(Category c) { mPrev = Gfx_Set((.)c); }
		public void Dispose() { Gfx_Set(mPrev); }
	}
	static int32 sCat;
	static int32 Gfx_Set(int32 c) { int32 o = sCat; sCat = c + 10; return o; }
	public static Scope1 Push(Category c) => .(c);
	public static int Cat => sCat;
}
class W0 { public int n; public virtual void KeyDown(String e) { n += 100; KeyDown((.)e.Length, true); } public virtual void KeyDown(int k, bool rep) { n += k; } }
class W1 : W0 { public override void KeyDown(int k, bool rep) { base.KeyDown(k, rep); n += 1000; } }
class W2 : W1 { public override void KeyDown(String e) { base.KeyDown(e); n += 10000; } }
class W3 : W2 { }
class Holder { public W3 mCur; }
struct Sel { public int a, b; public void Get(out int x, out int y) { x = a; y = b; } }
class Program
{
	Sel? mSel;
	public Event<Action> mOn ~ _.Dispose();
	static Kind2 Ret(bool ig) { return ig ? .Ignore : .ContinueFailure; }
	static int Count(List<Win> l) { int n = 0; for (var w in l) { if (w.mWF.HasFlag(.Tooltip)) n += 1; if (w.mWF.HasFlag(.Modal)) n += 10; } return n; }
	int Nest()
	{
		int got = 0;
		void Draw(int a, int b) { got += a * 10 + b; }
		void Draw()
		{
			mSel.Value.Get(var s, var e);
			Draw(s, e);
		}
		Draw();
		return got;
	}
	void On() { }
	public static int32 Main()
	{
		int r = 0;
		var l = scope List<Win>();
		l.Add(scope:: Win() { mWF = .Tooltip }); l.Add(scope:: Win() { mWF = .Modal | .Tooltip });
		if (Count(l) == 12) r |= 1;
		if (Ret(true) == .Ignore && Ret(false) == .ContinueFailure) r |= 2;
		using (Stats.Push(.Main)) { if (Stats.Cat == 11) r |= 4; }
		if (Stats.Cat == 10) r |= 8;
		var h = scope Holder(); h.mCur = scope W3();
		h.mCur.KeyDown(3, false); h.mCur.KeyDown("ab");
		if (h.mCur.n == 1003 + 100 + 2 + 1000 + 10000) r |= 16;
		var p = scope Program(); p.mSel = Sel() { a = 3, b = 4 };
		if (p.Nest() == 34) r |= 32;
		Program q = p;
		q.mOn.Add(new => p.On);
		q?.mOn.Remove(scope => p.On, true);
		if (!q.mOn.HasListeners) r |= 64;
		return (int32)r;
	}
}
