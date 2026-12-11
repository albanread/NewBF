// expect: 0
// N14: `&&` and `||` short-circuit: the right side runs only when the left
// does not decide the result (they used to evaluate both sides). A `case`
// binding on the right side is usable in the taken branch.
using System;
class Node { public int mV = 3; }
class Program {
	const bool cOff = false;
	static int sCalls;
	static Result<int> Get(int val) { sCalls++; if (val > 0) return .Ok(val); return .Err; }
	static bool Tick() { sCalls++; return true; }
	public static int32 Main() {
		int32 bad = 0;
		Node n = null;
		if (n != null && n.mV == 3) { bad += 1; }
		if (n == null || n.mV == 3) { } else { bad += 2; }
		if (false && (Get(5) case .Ok(let a))) { bad += 4; }
		if (cOff && Tick()) { bad += 4; }
		if (true || Tick()) { } else { bad += 4; }
		if (sCalls != 0) { bad += 8; }
		int val = 0;
		if (!cOff && (Get(5) case .Ok(let f))) { val = f; }
		if (val != 5 || sCalls != 1) { bad += 16; }
		bool b = Tick() && !Tick() || Tick();
		if (!b || sCalls != 4) { bad += 32; }
		int k = 0;
		while (k < 10 && (Get(k) case .Err)) { k++; }
		if (k != 1) { bad += 64; }
		return bad;
	}
}
