// expect: 0
// N34: a field declared `var` or `let` has its initializer's type; it used to
// become a pointer, whatever the value.
using System;
using System.Collections;

class Part { public int mV; public this(int v) { mV = v; } public int Get() { return mV; } }

class Whole {
	public var mA = 5;
	public let mB = 2.5f;
	var mPart = new Part(7) ~ delete _;
	var mList = new List<int32>() { 1, 2 } ~ delete _;
	public static var sOn = true;
	public static let sName = "abc";
	public int Sum() { return mPart.Get() + mList.Count + mA; }
}

class Program {
	public static int32 Main() {
		Whole w = scope .();
		w.mA++;
		if (w.Sum() != 15) { return 1; }
		if (w.mB * 2 != 5.0f) { return 2; }
		if (!Whole.sOn || Whole.sName.Length != 3) { return 3; }
		return 0;
	}
}
