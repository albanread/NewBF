// expect: 0
// N10: a user conversion operator converts where a value of its type is
// expected, and `(.)x` casts to the type its position expects. Both used to
// lower to `undef` (the conversion operator's return type was a `ptr`).
struct Meters {
	public int32 mV;
	public static implicit operator Meters(int32 v) {
		Meters m = default;
		m.mV = v;
		return m;
	}
}
class Program {
	static int32 Get(Meters m) { return m.mV; }
	static Meters Mk(int32 v) => (.)v;
	public static int32 Main() {
		int32 bad = 0;
		Meters a = 7;
		if (a.mV != 7) { bad += 1; }
		if (Get(9) != 9) { bad += 2; }
		float f = 3.75f;
		int32 i = (.)f;
		if (i != 3) { bad += 4; }
		Meters b = (.)11;
		if (b.mV != 11) { bad += 8; }
		if (Mk(13).mV != 13) { bad += 16; }
		return bad;
	}
}
