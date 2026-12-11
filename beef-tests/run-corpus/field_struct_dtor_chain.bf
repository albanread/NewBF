// expect: 42
// N4 (R-DE4): deleting a heap object destroys its value-struct fields after
// its own destructor chain: a field struct's `~this()` runs (fields in reverse
// declaration order), nested value structs too, and an `event` field's buffer
// is disposed. Through an interface the same happens (via the destroy thunk).
delegate void Ping();
class Log {
	public static int32 sOrder;
	public static void Mark(int32 d) { sOrder = sOrder * 10 + d; }
}
struct Res {
	public int32 mTag;
	public ~this() { Log.Mark(mTag); }
}
struct Pair {
	public Res mA;
	public Res mB;
}
interface IOwner { }
class Owner : IOwner {
	public Res mFirst;
	public Pair mPair;
	public event Ping OnPing;
	public ~this() { Log.Mark(9); }
	public static void Nop() { }
}
class Program {
	public static int32 Main() {
		Owner o = new Owner();
		o.mFirst.mTag = 1;
		o.mPair.mA.mTag = 2;
		o.mPair.mB.mTag = 3;
		o.OnPing += Owner.Nop;
		o.OnPing += Owner.Nop;
		delete o;                          // 9, then mPair (mB 3, mA 2), then mFirst 1
		int32 r = Log.sOrder;              // 9321
		Log.sOrder = 0;
		Owner o2 = new Owner();
		o2.mFirst.mTag = 0;
		o2.mPair.mA.mTag = 0;
		o2.mPair.mB.mTag = 0;
		IOwner i = o2;
		delete i;                          // 9, 0, 0, 0 -> 9000
		r = r - Log.sOrder - 279;          // 9321 - 9000 - 279 = 42
		return r;
	}
}
