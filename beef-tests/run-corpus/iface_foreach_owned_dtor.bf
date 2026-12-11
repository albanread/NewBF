// expect: 42
// N4: the enumerator a `foreach` over an `IEnumerable<T>` obtains is owned by
// the loop; when the loop ends (fall-off and `break`) its REAL destructor runs
// through its ClassVData (N3 only freed it).
class Log {
	public static int32 sDtors;
}
class Upto : IEnumerator<int32> {
	int32 mCur;
	int32 mEnd;
	public this(int32 end) { mEnd = end; }
	public Result<int32> GetNext() {
		if (mCur >= mEnd)
			return .Err;
		mCur++;
		return .Ok(mCur);
	}
	public ~this() { Log.sDtors++; }
}
class Range : IEnumerable<int32> {
	int32 mEnd;
	public this(int32 end) { mEnd = end; }
	public IEnumerator<int32> GetEnumerator() { return new Upto(mEnd); }
}
class Program {
	static int32 Sum(IEnumerable<int32> e, int32 stop) {
		int32 s = 0;
		for (var x in e) {
			if (x == stop)
				break;
			s += x;
		}
		return s;
	}
	public static int32 Main() {
		Range r = new Range(6);
		int32 t = Sum(r, 100);           // 1..6 = 21, dtor 1
		t += Sum(r, 4);                  // 1+2+3 = 6 -> 27, dtor 2 (break)
		delete r;
		return t + Log.sDtors * 7 + 1;   // 27 + 14 + 1 = 42
	}
}
