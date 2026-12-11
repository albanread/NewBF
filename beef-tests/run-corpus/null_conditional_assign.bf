// expect: 0
// N13: `a?.F = v` assigns (field or property) only when `a` is not null,
// and then does not evaluate `v`.
class ClassA {
	public int mA = 100;
	public int Prop { set { mA = value; } }
	public int GetVal() { return 123; }
}
class Program {
	static int sCalls = 0;
	static int Count() { sCalls++; return 5; }
	public static int32 Main() {
		int32 bad = 0;
		ClassA ca = scope .();
		ca?.Prop = ca.GetVal();
		if (ca.mA != 123) { bad += 1; }
		ca?.mA = Count();
		if (ca.mA != 5 || sCalls != 1) { bad += 2; }
		ca = null;
		ca?.Prop = ca.GetVal();
		ca?.mA = Count();
		if (sCalls != 1) { bad += 4; }
		return bad;
	}
}
