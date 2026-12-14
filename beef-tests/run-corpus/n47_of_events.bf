// expect: 118
// N47: an event reached through `?.`, and its delegates one by one.
using System;
using System.Collections;
class Act { public Event<delegate void(int)> mOnClosed ~ _.Dispose(); public Event<delegate bool()> mOnQuery ~ _.Dispose(); }
class Menu { public Act mAct = new Act() ~ delete _; public this() { } }
class Wid { public Menu mMenu ~ delete _; public virtual void KeyDown(int k, bool rep) { mKey += k; } public int mKey; }
class MenuWid : Wid { public override void KeyDown(int k, bool rep) { base.KeyDown(k * 2, rep); } }
class Program
{
	static mixin Scale(var val)
	{
		float f = val * 2.0f;
		f
	}
	static MenuWid mCur;
	public static int32 Main()
	{
		mCur = scope MenuWid();
		mCur.mMenu = new Menu();
		int got = 0;
		mCur.mMenu.mAct.mOnClosed.Add(new [&] (n) => { got += n; });
		mCur.mMenu.mAct.mOnClosed(5);
		mCur?.mMenu.mAct.mOnClosed.Dispose();
		mCur.mMenu.mAct.mOnClosed(50);
		if (mCur != null) mCur.KeyDown(3, false);
		mCur.mMenu.mAct.mOnQuery.Add(new () => true);
		mCur.mMenu.mAct.mOnQuery.Add(new () => false);
		bool hadFalse = false;
		for (var handler in mCur.mMenu.mAct.mOnQuery)
			if (!handler())
				hadFalse = true;
		List<Act> acts = scope .();
		acts.Count = 3;
		acts[1] = null;
		List<String> strs = scope .();
		strs.Add(new String("a"));
		ClearAndDeleteItems(strs);
		return (int32)(got + mCur.mKey + (hadFalse ? 100 : 0) + acts.Count + strs.Count + (int)Scale!(2)); // 5+6+100+3+0+4 = 118
	}
}
