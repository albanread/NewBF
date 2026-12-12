// expect: 0
// N24: delegate-typed fields (upstream FuncRefs.TestA): `Action mAct;` holds
// a delegate, is called as `mAct()` inside the type and `w.mAct()` outside,
// takes a lambda that captures `this` (its parameter types from the field),
// a bound `scope => obj`, is passed on as `=> mAct`, and is deleted with
// its closure (the guard sees no leak).
using System;
class Invoker { public int mA = 111; public void Invoke() { mA += 222; } }
class Widget {
	public int32 mCount;
	public Action mAct;
	public Func<int32, int32> mF;
	public delegate int32(int32 a, int32 b) mOp;
	public this() {
		mAct = new () => { mCount += 1; };
		mF = new (x) => x + mCount;
		mOp = new (a, b) => a * b + mCount;
	}
	public ~this() { delete mAct; delete mF; delete mOp; }
	public void Fire() { mAct(); }
}
class Runner {
	Action mAct;
	public void DoIt<TDlg>(TDlg dlg) where TDlg : delegate void() { dlg(); }
	public int Run() {
		Invoker invoker = scope .();
		mAct = scope => invoker;
		mAct();
		if (invoker.mA != 333) return 1;
		DoIt(=> mAct);
		if (invoker.mA != 555) return 2;
		return 0;
	}
}
class Program {
	public static int32 Main() {
		int32 bad = 0;
		let w = new Widget();
		w.Fire();
		w.mAct();
		if (w.mCount != 2) bad |= 1;
		if (w.mF(5) != 7) bad |= 2;
		if (w.mOp(3, 4) != 14) bad |= 4;
		delete w;
		let r = scope Runner();
		if (r.Run() != 0) bad |= 8;
		return bad;
	}
}
