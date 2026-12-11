// expect: 0
// N13: `scope S()` of a value struct with a destructor runs it when the
// scope ends (once, on every exit path), as a `S s = .()` local does.
struct S {
	public static int sLog = 0;
	public int mId;
	public this(int id) { mId = id; }
	public ~this() { sLog = sLog * 10 + mId; }
}
class Program {
	static int Early(bool b) {
		S* p = scope S(3);
		if (b) { return p.mId; }
		S* q = scope S(4);
		return q.mId;
	}
	public static int32 Main() {
		int32 bad = 0;
		{
			S* a = scope S(1);
			S* b = scope S(2);
			if (S.sLog != 0 || a.mId != 1 || b.mId != 2) { bad += 1; }
		}
		if (S.sLog != 21) { bad += 2; }
		S.sLog = 0;
		Early(true);
		if (S.sLog != 3) { bad += 4; }
		S.sLog = 0;
		Early(false);
		if (S.sLog != 43) { bad += 8; }
		return bad;
	}
}
