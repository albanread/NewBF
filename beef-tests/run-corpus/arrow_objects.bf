// expect: 15
// N35: `=> obj`, `=> ev` and `=> dlg` as delegates.
using System;
class Inv { public int mA = 111; public void Invoke() { mA += 222; } }
class Num { public int mN; }
class TestA {
	Action mAct;
	Event<Action> mEvt ~ _.Dispose();
	public void DoIt<TDlg>(TDlg dlg) where TDlg : delegate void() { dlg(); }
	public int G() {
		Inv invoker = scope .();
		mEvt.Add(new => invoker);
		DoIt(=> mEvt);
		DoIt(=> invoker);
		mAct = scope => invoker;
		mAct();
		DoIt(=> mAct);
		DoIt(scope => mAct);
		Num n = scope .();
		Event<delegate void(int)> e = default;
		e.Add(new (x) => { n.mN += x; });
		e.Add(new (x) => { n.mN += 2 * x; });
		delegate void(int) all = scope => e;
		all(5);
		e.Dispose();
		return invoker.mA + n.mN;
	}
}
class Program {
	public static int32 Main() { TestA t = scope .(); return (.)(t.G() - 111 - 5 * 222); }
}
