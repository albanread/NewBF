// expect: 4321
// N5: a value-struct local whose type has `~this()` is destroyed at the end of
// its block, in reverse declaration order, on normal fall-through exit. A
// struct holding such a field destroys the field too (R-DE4, local twin).
class Log {
	public static int32 sOrder;
	public static void Mark(int32 d) { sOrder = sOrder * 10 + d; }
}
struct Res {
	public int32 mTag;
	public this(int32 t) { mTag = t; }
	public ~this() { Log.Mark(mTag); }
}
struct Holder {
	public Res mR;
	public int32 mX;
}
class Program {
	static void Run() {
		Holder h = .();
		h.mR.mTag = 1;
		{
			Res a = .(3);
			Res b = .(4);
		}                                  // 4 then 3
		Res c = .(2);
	}                                      // 2 then h.mR (1)
	public static int32 Main() {
		Run();
		return Log.sOrder;
	}
}
