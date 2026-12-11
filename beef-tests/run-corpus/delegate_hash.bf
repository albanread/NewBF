// expect: 0
// N16: `dlg.GetHashCode()` of a delegate or `function` value is its code
// address, as upstream's Delegate.GetHashCode (`(int)mFuncPtr`): the closures
// one lambda makes on each loop pass hash alike.
using System;
class Program {
	static int Two() => 2;
	public static int32 Main() {
		int32 bad = 0;
		int hits = 0;
		Action first = null;
		int firstHash = 0;
		for (int i = 0; i < 3; i++) {
			Action act = scope:: [&] () => { hits++; };
			act();
			if (i == 0) { first = act; firstHash = act.GetHashCode(); }
			else if (act.GetHashCode() != firstHash) { bad += 1; }
		}
		if (hits != 3) { bad += 2; }
		function int() f = => Two;
		function int() g = => Two;
		if (f.GetHashCode() != g.GetHashCode() || f.GetHashCode() == 0) { bad += 4; }
		return bad;
	}
}
