// expect: 42
// N4: bare field names inside class bodies mean `this.name` (reads, writes,
// compound assignment, ++), bare static names the type's static, and bare
// method calls `this.M()` — including members inherited from a base class.
class Base {
	public int32 mBase = 0;
	public int32 BaseTwice() { return mBase * 2; }
}
class Counter : Base {
	int32 mVal;
	static int32 sCount;
	public this(int32 v) { mVal = v; mBase = 1; sCount = 5; }
	public int32 Get() { return mVal; }
	public void Add(int32 n) { mVal += n; mVal++; }
	public int32 Shadow() { int32 mVal = 100; return mVal; }
	public int32 Calls() { return Get() + BaseTwice() + sCount; }
}
class Program {
	public static int32 Main() {
		Counter c = new Counter(10);
		c.Add(4);              // 15
		int32 r = c.Get();     // 15
		r += c.Shadow() - 100; // 15
		r += c.Calls();        // 15 + 2 + 5 = 22 -> 37
		delete c;
		return r + 5;    // 37 + 5
	}
}
